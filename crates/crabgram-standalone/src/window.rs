use core::{mem, num::NonZeroU32};
use std::{rc::Rc, time::Instant};

use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint, Transform};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{
        ElementState, KeyEvent, MouseButton, MouseScrollDelta, Touch, TouchPhase, WindowEvent,
    },
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{Key, NamedKey},
    window::{Window, WindowId},
};

use crate::{
    App, CONTENT, render,
    strip::{ContentPoint, SCALES},
};

const PIXELS_PER_STEP: f64 = 32.0;

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Press(ContentPoint),
    Move(ContentPoint),
    Release,
    Wheel(i8, ContentPoint),
    Escape,
}

#[derive(Clone, Copy, Debug)]
pub struct Wake;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Pointer {
    Down(PhysicalPosition<f64>),
    Move(PhysicalPosition<f64>),
    Up,
}

#[derive(Default)]
struct Finger(Option<u64>);

impl Finger {
    fn follow(&mut self, touch: Touch) -> Option<Pointer> {
        let followed = self.0 == Some(touch.id);

        match touch.phase {
            TouchPhase::Started if self.0.is_none() => {
                self.0 = Some(touch.id);
                Some(Pointer::Down(touch.location))
            }
            TouchPhase::Moved if followed => Some(Pointer::Move(touch.location)),
            TouchPhase::Ended | TouchPhase::Cancelled if followed => {
                self.0 = None;
                Some(Pointer::Up)
            }
            _ => None,
        }
    }
}

fn window_size(scale: f32) -> LogicalSize<f32> {
    LogicalSize::new(CONTENT.0 as f32 * scale, CONTENT.1 as f32 * scale)
}

fn scale_within(display: LogicalSize<f32>) -> f32 {
    SCALES
        .into_iter()
        .rev()
        .find(|&scale| {
            let window = window_size(scale);

            window.width <= display.width && window.height <= display.height
        })
        .unwrap_or(SCALES[0])
}

fn opening_scale(event_loop: &ActiveEventLoop) -> f32 {
    event_loop
        .available_monitors()
        .filter(|display| display.size().width > 0)
        .map(|display| scale_within(display.size().to_logical(display.scale_factor())))
        .reduce(f32::min)
        .unwrap_or(1.0)
}

struct Surface {
    window: Rc<Window>,
    buffer: softbuffer::Surface<Rc<Window>, Rc<Window>>,
    stretched: Option<Pixmap>,
}

fn stretch<'a>(
    target: &'a mut Option<Pixmap>,
    picture: &Pixmap,
    (width, height): (u32, u32),
) -> Option<&'a Pixmap> {
    let stretched = render::resized(target, (width, height))?;

    stretched.draw_pixmap(
        0,
        0,
        picture.as_ref(),
        &PixmapPaint {
            quality: FilterQuality::Bilinear,
            blend_mode: BlendMode::Source,
            ..PixmapPaint::default()
        },
        Transform::from_scale(
            width as f32 / picture.width() as f32,
            height as f32 / picture.height() as f32,
        ),
        None,
    );
    Some(stretched)
}

#[derive(Debug, thiserror::Error)]
pub enum WindowError {
    #[error("the window's event loop failed")]
    EventLoop {
        #[source]
        source: winit::error::EventLoopError,
    },
    #[error("cannot open a window")]
    Open {
        #[source]
        source: winit::error::OsError,
    },
    #[error("cannot draw into the window")]
    Draw {
        #[source]
        source: softbuffer::SoftBufferError,
    },
}

impl Surface {
    fn open(event_loop: &ActiveEventLoop, title: &str) -> Result<Self, WindowError> {
        let size = window_size(opening_scale(event_loop));
        let attributes = Window::default_attributes()
            .with_title(title)
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size);
        let window = Rc::new(
            event_loop
                .create_window(attributes)
                .map_err(|source| WindowError::Open { source })?,
        );
        let draw = |source| WindowError::Draw { source };
        let display = softbuffer::Context::new(Rc::clone(&window)).map_err(draw)?;
        let buffer = softbuffer::Surface::new(&display, Rc::clone(&window)).map_err(draw)?;

        Ok(Self {
            window,
            buffer,
            stretched: None,
        })
    }

    fn set_scale(&self, scale: f32) {
        let size = window_size(scale);

        self.window.set_min_inner_size(Some(size));
        self.window.set_max_inner_size(Some(size));
        let _ = self.window.request_inner_size(size);
    }

    fn pixel_ratio(&self) -> f32 {
        self.window.scale_factor() as f32
    }

    fn scale(&self) -> f32 {
        self.content_scale() / self.pixel_ratio()
    }

    fn content_scale(&self) -> f32 {
        let size = self.window.inner_size();
        let (content_width, content_height) = CONTENT;
        let scale = (size.width as f32 / content_width as f32)
            .min(size.height as f32 / content_height as f32);

        if scale > 0.0 {
            scale
        } else {
            self.pixel_ratio()
        }
    }

    fn position(&self, at: PhysicalPosition<f64>) -> ContentPoint {
        let size = self.window.inner_size();
        let (content_width, content_height) = CONTENT;

        ContentPoint::new(
            (at.x * f64::from(content_width) / f64::from(size.width.max(1))) as f32,
            (at.y * f64::from(content_height) / f64::from(size.height.max(1))) as f32,
        )
    }

    fn show(&mut self, picture: &Pixmap) -> Result<(), WindowError> {
        let size = self.window.inner_size();
        let (Some(width), Some(height)) =
            (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
        else {
            return Ok(());
        };
        let fits = (picture.width(), picture.height()) == (size.width, size.height);
        let Some(picture) = (if fits {
            Some(picture)
        } else {
            stretch(&mut self.stretched, picture, (size.width, size.height))
        }) else {
            return Ok(());
        };
        let draw = |source| WindowError::Draw { source };

        self.buffer.resize(width, height).map_err(draw)?;

        let mut buffer = self.buffer.buffer_mut().map_err(draw)?;

        for (pixel, native) in picture.pixels().iter().zip(buffer.iter_mut()) {
            *native = u32::from(pixel.red()) << 16
                | u32::from(pixel.green()) << 8
                | u32::from(pixel.blue());
        }

        buffer.present().map_err(draw)
    }
}

struct Runner<'a> {
    app: App,
    title: &'a str,
    surface: Option<Surface>,
    error: Option<WindowError>,
    cursor: PhysicalPosition<f64>,
    pressed: bool,
    finger: Finger,
    wheel: f64,
    touched: bool,
    next_frame: Option<Instant>,
}

impl Runner<'_> {
    fn close(&mut self) {
        if let Some(surface) = self.surface.take() {
            surface.window.set_visible(false);
        }
    }

    fn input(&mut self, event: Event) {
        if let Some(surface) = &self.surface {
            if let Some(scale) = self.app.input(event) {
                surface.set_scale(scale);
                // Wayland resizes at once and sends no `Resized`.
                self.app.resized(surface.scale());
            }

            self.touched = true;
        }
    }

    fn point(&mut self, pointer: Pointer) {
        match pointer {
            Pointer::Down(at) => {
                self.cursor = at;
                self.pressed = true;
                self.input(Event::Press(self.position()));
            }
            Pointer::Move(at) => {
                self.cursor = at;

                if self.pressed {
                    self.input(Event::Move(self.position()));
                }
            }
            Pointer::Up => {
                self.pressed = false;
                self.input(Event::Release);
            }
        }
    }

    fn scroll(&mut self, delta: MouseScrollDelta) {
        let pixel_ratio = self
            .surface
            .as_ref()
            .map(Surface::pixel_ratio)
            .map_or(1.0, f64::from);

        self.wheel += match delta {
            MouseScrollDelta::LineDelta(_, lines) => f64::from(lines),
            MouseScrollDelta::PixelDelta(pixels) => pixels.y / (PIXELS_PER_STEP * pixel_ratio),
        };

        let steps = self.wheel.trunc();

        self.wheel -= steps;

        if steps != 0.0 {
            self.input(Event::Wheel(
                steps.clamp(-127.0, 127.0) as i8,
                self.position(),
            ));
        }
    }

    fn position(&self) -> ContentPoint {
        self.surface
            .as_ref()
            .map_or(ContentPoint::new(0.0, 0.0), |it| it.position(self.cursor))
    }
}

impl ApplicationHandler<Wake> for Runner<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.surface.is_some() {
            return;
        }

        match Surface::open(event_loop, self.title) {
            Ok(surface) => {
                self.app.resized(surface.scale());
                self.surface = Some(surface);
            }
            Err(error) => {
                self.error = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                self.close();
                event_loop.exit();
            }
            WindowEvent::RedrawRequested => {
                if let Some(surface) = &mut self.surface
                    && let Some(picture) = self.app.draw(surface.content_scale())
                    && let Err(error) = surface.show(picture)
                {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(surface) = &self.surface {
                    self.app.resized(surface.scale());
                }
                self.touched = true;
            }
            WindowEvent::CursorMoved { position, .. } => self.point(Pointer::Move(position)),
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.point(match state {
                ElementState::Pressed => Pointer::Down(self.cursor),
                ElementState::Released => Pointer::Up,
            }),
            WindowEvent::Touch(touch) => {
                if let Some(pointer) = self.finger.follow(touch) {
                    self.point(pointer);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => self.scroll(delta),
            WindowEvent::KeyboardInput {
                event:
                    KeyEvent {
                        logical_key: Key::Named(NamedKey::Escape),
                        state: ElementState::Pressed,
                        ..
                    },
                ..
            } => self.input(Event::Escape),
            _ => {}
        }
    }

    /// [`Self::about_to_wait`] takes what woke the window.
    fn user_event(&mut self, _: &ActiveEventLoop, _: Wake) {}

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(surface) = &self.surface else {
            return;
        };
        let now = Instant::now();

        if !self.touched
            && let Some(next) = self.next_frame.filter(|next| now < *next)
        {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
            return;
        }

        let (changed, interval) = self.app.advance();

        if mem::take(&mut self.touched) || changed {
            surface.window.request_redraw();
        }

        self.next_frame = interval.map(|interval| now + interval);
        event_loop.set_control_flow(
            self.next_frame
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        );
    }
}

pub fn run(event_loop: EventLoop<Wake>, title: &str, app: App) -> Result<(), WindowError> {
    let mut runner = Runner {
        app,
        title,
        surface: None,
        error: None,
        cursor: PhysicalPosition::new(0.0, 0.0),
        pressed: false,
        finger: Finger::default(),
        wheel: 0.0,
        touched: true,
        next_frame: None,
    };

    let ran = event_loop
        .run_app(&mut runner)
        .map_err(|source| WindowError::EventLoop { source });

    runner.close();
    drop(runner.app);
    ran?;
    runner.error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;
    use tiny_skia::Color;
    use winit::event::DeviceId;

    use super::*;

    #[rstest]
    #[case::small((800, 480), 0.5)]
    #[case::too_small_for_any((600, 400), 0.5)]
    #[case::hd((1280, 720), 0.75)]
    #[case::as_large_as_the_window(CONTENT, 1.0)]
    #[case::full_hd((1920, 1080), 1.0)]
    #[case::too_low((3840, 500), 1.0)]
    #[case::qhd((2560, 1440), 1.5)]
    #[case::uhd((3840, 2160), 2.0)]
    fn the_window_opens_at_the_largest_scale_its_display_holds(
        #[case] (width, height): (u32, u32),
        #[case] scale: f32,
    ) {
        assert_eq!(
            scale_within(LogicalSize::new(width as f32, height as f32)),
            scale
        );
    }

    #[rstest]
    #[case(TouchPhase::Ended)]
    #[case(TouchPhase::Cancelled)]
    fn only_the_first_finger_moves_the_pointer_until_it_lifts(#[case] lift: TouchPhase) {
        let at = |id| PhysicalPosition::new(id as f64, 2.0);
        let mut finger = Finger::default();
        let mut follow = |id, phase| {
            finger.follow(Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: at(id),
                force: None,
                id,
            })
        };

        assert_eq!(follow(1, TouchPhase::Moved), None);
        assert_eq!(follow(1, TouchPhase::Started), Some(Pointer::Down(at(1))));
        assert_eq!(follow(2, TouchPhase::Started), None);
        assert_eq!(follow(2, TouchPhase::Moved), None);
        assert_eq!(follow(2, lift), None);
        assert_eq!(follow(1, TouchPhase::Moved), Some(Pointer::Move(at(1))));
        assert_eq!(follow(1, lift), Some(Pointer::Up));
        assert_eq!(follow(2, TouchPhase::Started), Some(Pointer::Down(at(2))));
    }

    #[rstest]
    fn a_stretched_picture_fills_the_window_in_place_of_the_last_one() {
        let mut target = None;
        let blue = Color::from_rgba8(0, 0, 255, 255);

        for (left, right) in [(Color::WHITE, blue), (blue, Color::TRANSPARENT)] {
            let mut picture = Pixmap::new(20, 2).unwrap();

            for (index, pixel) in picture.pixels_mut().iter_mut().enumerate() {
                let color = if index % 20 < 10 { left } else { right };

                *pixel = color.premultiply().to_color_u8();
            }

            let stretched = stretch(&mut target, &picture, (30, 9)).unwrap();
            let color_at = |x, y| stretched.pixel(x, y).unwrap().demultiply();

            assert_eq!((stretched.width(), stretched.height()), (30, 9));

            for y in [0, 8] {
                assert_eq!(color_at(0, y), left.to_color_u8());
                assert_eq!(color_at(12, y), left.to_color_u8());
                assert_eq!(color_at(17, y), right.to_color_u8());
                assert_eq!(color_at(29, y), right.to_color_u8());
            }
        }
    }
}
