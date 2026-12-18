//! Animation helpers for the settings window. Everything snaps to its end
//! state when Windows "Animation effects" is off.

use eframe::egui;

/// Whether the settings window animates (read once from Windows at start).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Motion {
    pub enabled: bool,
}

impl Motion {
    /// Progress 0.0..=1.0 towards `on`, animated over `secs`; jumps straight
    /// to the end when animations are off.
    pub fn t(&self, ctx: &egui::Context, id: egui::Id, on: bool, secs: f32) -> f32 {
        let secs = if self.enabled { secs } else { 0.0 };
        ctx.animate_bool_with_time(id, on, secs)
    }
}

impl Motion {
    /// Progress 0.0..=1.0 of an animation that started at egui time `start`
    /// and lasts `secs`; keeps the window repainting until it is done.
    pub fn progress(&self, ctx: &egui::Context, start: f64, secs: f32) -> f32 {
        if !self.enabled || secs <= 0.0 {
            return 1.0;
        }
        let elapsed = ctx.input(|i| i.time) - start;
        let t = (elapsed / f64::from(secs)).clamp(0.0, 1.0) as f32;
        if t < 1.0 {
            ctx.request_repaint();
        }
        t
    }
}

/// Fast start, gentle stop.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Goes a little past 1.0 and settles back, for switch knobs.
pub fn overshoot(t: f32) -> f32 {
    // The standard "ease out back" curve: peaks about 10 % past the end.
    const C1: f32 = 1.701_58;
    const C3: f32 = C1 + 1.0;
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * u.powi(3) + C1 * u.powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs one frame and returns `f`'s value.
    fn frame(ctx: &egui::Context, mut f: impl FnMut(&egui::Context) -> f32) -> f32 {
        let mut v = -1.0;
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| v = f(ui.ctx()));
        out.textures_delta.clear();
        v
    }

    #[test]
    fn disabled_snaps_to_end() {
        let ctx = egui::Context::default();
        let motion = Motion { enabled: false };
        let id = egui::Id::unique("snap");
        for _ in 0..3 {
            frame(&ctx, |_| 0.0);
        }
        assert!(
            !ctx.has_requested_repaint(),
            "an idle frame asks for nothing"
        );
        let first = frame(&ctx, |c| motion.t(c, id, false, 0.2));
        assert_eq!(first, 0.0);
        let after = frame(&ctx, |c| motion.t(c, id, true, 0.2));
        assert_eq!(after, 1.0, "no animation frames when motion is off");
        assert!(!ctx.has_requested_repaint(), "nothing left to animate");
    }

    #[test]
    fn enabled_starts_moving_not_jumping() {
        let ctx = egui::Context::default();
        let motion = Motion { enabled: true };
        let id = egui::Id::unique("anim");
        frame(&ctx, |c| motion.t(c, id, false, 0.2));
        let v = frame(&ctx, |c| motion.t(c, id, true, 0.2));
        assert!(v < 1.0, "animates instead of jumping, got {v}");
    }

    fn frame_at(ctx: &egui::Context, time: f64, mut f: impl FnMut(&egui::Context) -> f32) -> f32 {
        let mut v = -1.0;
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| v = f(ui.ctx()));
        out.textures_delta.clear();
        v
    }

    #[test]
    fn progress_runs_from_start_to_end() {
        let ctx = egui::Context::default();
        let on = Motion { enabled: true };
        assert_eq!(frame_at(&ctx, 10.0, |c| on.progress(c, 10.0, 0.2)), 0.0);
        let mid = frame_at(&ctx, 10.1, |c| on.progress(c, 10.0, 0.2));
        assert!((mid - 0.5).abs() < 1e-3, "{mid}");
        assert_eq!(frame_at(&ctx, 11.0, |c| on.progress(c, 10.0, 0.2)), 1.0);
        let off = Motion { enabled: false };
        assert_eq!(frame_at(&ctx, 10.0, |c| off.progress(c, 10.0, 0.2)), 1.0);
    }

    #[test]
    fn ease_out_bounds() {
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(-1.0), 0.0);
        assert_eq!(ease_out(2.0), 1.0);
        assert!(ease_out(0.5) > 0.5, "eases out");
        let mut last = 0.0;
        for i in 1..=100 {
            let v = ease_out(i as f32 / 100.0);
            assert!(v >= last);
            last = v;
        }
    }

    #[test]
    fn overshoot_ends_at_1() {
        assert_eq!(overshoot(0.0), 0.0);
        assert!((overshoot(1.0) - 1.0).abs() < 1e-6);
        let peak = (1..100)
            .map(|i| overshoot(i as f32 / 100.0))
            .fold(0.0, f32::max);
        assert!(peak > 1.02 && peak < 1.2, "small overshoot, peak {peak}");
        assert_eq!(overshoot(5.0), 1.0);
    }
}
