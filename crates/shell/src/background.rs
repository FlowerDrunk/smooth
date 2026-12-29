//! A non-interactive layer behind the bar, inside its existing monitor window.
use crate::state::State;
use smooth_compose::glass::{span, ui_color};
use smooth_core::bar_background::{distance, Tones, STOPS};
use smooth_core::color::rgb;
use smooth_core::config::{Edge, Glass};
use smooth_platform::util::Monitor;
use std::time::Duration;
use windows::core::{h, Result};
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub monitor: isize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
}

pub struct Background {
    pub visual: ContainerVisual,
    blur: Option<SpriteVisual>,
    stops: Vec<CompositionColorGradientStop>,
    current: Tones,
    desktop: bool,
    pub row: Row,
}

impl Background {
    pub fn new(c: &Compositor, m: &Monitor, height: i32, st: &State) -> Result<Self> {
        let top = st.cfg.bar.edge == Edge::Top;
        let y = if top { 0 } else { m.h - height };
        let size = Vector2 { X: m.w as f32, Y: height as f32 };
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(size)?;
        visual.SetOffset(Vector3 { X: 0., Y: y as f32, Z: 0. })?;
        let blur = if let Ok(brush) = c.CreateHostBackdropBrush() {
            let v = c.CreateSpriteVisual()?;
            v.SetSize(size)?;
            v.SetBrush(&brush)?;
            visual.Children()?.InsertAtTop(&v)?;
            Some(v)
        } else {
            None
        };
        let base = c.CreateSpriteVisual()?;
        base.SetSize(size)?;
        let wash = c.CreateLinearGradientBrush()?;
        wash.SetStartPoint(Vector2 { X: 0., Y: 0. })?;
        wash.SetEndPoint(Vector2 { X: 1., Y: 0. })?;
        let current = desktop(st);
        let mut stops = vec![];
        for (i, color) in current.iter().enumerate() {
            let stop = c.CreateColorGradientStopWithOffsetAndColor((i as f32 + 0.5) / STOPS as f32, ui_color(*color))?;
            wash.ColorStops()?.Append(&stop)?;
            stops.push(stop);
        }
        base.SetBrush(&wash)?;
        visual.Children()?.InsertAtTop(&base)?;

        // A soft falloff towards the outside, mirrored for a top bar.
        let glaze = c.CreateLinearGradientBrush()?;
        glaze.SetStartPoint(Vector2 { X: 0., Y: if top { 1. } else { 0. } })?;
        glaze.SetEndPoint(Vector2 { X: 0., Y: if top { 0. } else { 1. } })?;
        for (position, alpha) in [(0.0, 0.0), (1.0, 0.095)] {
            glaze.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(position, ui_color(rgb(0x7389aa).alpha(alpha)))?)?;
        }
        let sheen = c.CreateSpriteVisual()?;
        sheen.SetSize(size)?;
        sheen.SetBrush(&glaze)?;
        visual.Children()?.InsertAtTop(&sheen)?;

        // Read inside the neighbouring window, beyond its border and the islands' shadows.
        let inset = (8.0 * m.scale).round() as i32;
        let row = Row { monitor: m.id, x: m.x, y: m.y + if top { height + inset } else { y - inset - 1 }, width: m.w };
        Ok(Self { visual, blur, stops, current, desktop: true, row })
    }

    pub fn paint(&mut self, c: &Compositor, st: &State, app: Option<Tones>) -> Result<()> {
        let next = app.unwrap_or_else(|| desktop(st));
        if self.desktop != app.is_none() {
            if let Some(blur) = &self.blur {
                blur.SetIsVisible(app.is_none())?;
            }
            self.desktop = app.is_none();
        }
        for ((stop, was), color) in self.stops.iter().zip(&mut self.current).zip(next) {
            if distance(*was, color) < 0.035 {
                continue;
            }
            if st.look.animations {
                let fade = c.CreateColorKeyFrameAnimation()?;
                fade.InsertKeyFrame(1.0, ui_color(color))?;
                fade.SetDuration(span(Duration::from_millis(180)))?;
                stop.StartAnimation(h!("Color"), &fade)?;
            } else {
                stop.StopAnimation(h!("Color"))?;
                stop.SetColor(ui_color(color))?;
            }
            *was = color;
        }
        Ok(())
    }
}

fn desktop(st: &State) -> Tones {
    let glass = st.look.transparency && st.cfg.look.glass != Glass::Solid;
    let tint = if st.pal.dark { rgb(0x363e4d) } else { rgb(0xe6ecf6) };
    [tint.alpha(if glass { 0.63 } else { 1.0 }); STOPS]
}
