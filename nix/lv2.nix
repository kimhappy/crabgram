{
  runCommand,
  lv2,
  inputs,
}:
runCommand "lv2-bundles" { } ''
  mkdir -p $out
  cp -r ${lv2}/lib/lv2/* $out/
  cp -r ${inputs.darkglass-lv2-extensions}/dg-* $out/
  cp -r ${inputs.kxstudio-lv2-extensions}/kx-* $out/
  chmod -R u+w $out

  for overlay in blocked inactive inUse unavailable; do
    printf '\ndgcs:%s\n    a rdf:Property , owl:ObjectProperty ;\n    rdfs:range dgcs:Overlay ;\n    rdfs:label "%s" .\n' \
        "$overlay" "$overlay" >> $out/dg-custom-styling.lv2/custom-styling.ttl
  done
''
