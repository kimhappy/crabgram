{
  runCommand,
  gcc,
  pigz,
  zstd,
  inputs,
}:
let
  prefix = gcc.targetPrefix;
in
runCommand "libnickel"
  {
    nativeBuildInputs = [
      gcc.cc
      gcc.bintools.bintools
      pigz
      zstd
    ];
  }
  ''
    # This gcc reads only zlib in LTO sections, but libnickel has zstd.
    recompress() {
      local object="$1" name file
      local names dumps=() updates=()

      mapfile -t names < <(${prefix}readelf -SW "$object" | grep -o '\.gnu\.lto_[^ ]*')
      mkdir sections

      for name in "''${names[@]}"; do
        dumps+=(--dump-section "$name=sections/$name")
      done

      ${prefix}objcopy "''${dumps[@]}" "$object" /dev/null

      for name in "''${names[@]}"; do
        file="sections/$name"

        if [[ $name == .gnu.lto_.lto.* ]]; then
          mark_as_zlib "$file"
        elif zstd -tq "$file" 2>/dev/null; then
          zstd -dqc "$file" | pigz -z > recompressed
          mv recompressed "$file"
        fi

        updates+=(--update-section "$name=$file")
      done

      ${prefix}objcopy "''${updates[@]}" "$object"
    }

    # Bytes 6 and 7 of the section hold the compression: 1 for zstd, 0 for zlib.
    mark_as_zlib() {
      printf '\0\0' | dd of="$1" bs=1 seek=6 conv=notrunc status=none
    }

    ${prefix}ar x ${inputs.plugin-builder}/plugins-dep/package/libnickel/libnickel-gcc15.a
    recompress libnickel.o

    ${prefix}gcc -mcpu=cortex-a76.cortex-a55 -fPIC -ffunction-sections -fdata-sections \
        -r -nostdlib -flinker-output=nolto-rel -Wl,--gc-sections \
        -Wl,-u,nickel_init,-u,nickel_license_run_begin,-u,nickel_license_run_silence,-u,nickel_license_interface \
        -Wl,--whole-archive libnickel.o \
        -o nickel.o
    ${prefix}objcopy --strip-symbol=_unused_exposed_symbol_function nickel.o

    mkdir -p $out/lib
    ${prefix}ar rcs $out/lib/libnickel.a nickel.o
  ''
