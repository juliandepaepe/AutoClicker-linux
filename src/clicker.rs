//! The click loop. It runs on its own thread and can always be stopped.
use crate::app::{Event, Input, Notify};
use crate::log;
use crate::settings::BUTTONS;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub interval: Duration,
    pub delay: Duration,
    /// Zero = no limit.
    pub duration: Duration,
    pub hold: Duration,
    pub button: usize,
}

pub struct Clicker {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Clicker {
    pub fn start(p: Params, input: Arc<dyn Input>, notify: Notify) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        Clicker { stop, thread: Some(thread::spawn(move || run(p, &*input, &notify, &flag))) }
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Dropping waits for the thread, so the mouse button is released before anything else happens.
impl Drop for Clicker {
    fn drop(&mut self) {
        self.stop();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// Sleeps in short steps (accurate on Windows too, unlike waiting on a condition). True = stop was requested.
fn wait_until(t: Instant, stop: &AtomicBool) -> bool {
    loop {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        let left = t.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        thread::sleep(left.min(Duration::from_millis(20)));
    }
}

/// A pressed button. Dropping it ALWAYS releases it: on stop, on an error and on a panic.
struct Pressed<'a>(&'a dyn Input, usize);
impl Drop for Pressed<'_> {
    fn drop(&mut self) {
        if let Err(e) = self.0.button(self.1, false) {
            log::warn(format!("Button up failed: {e}"));
        }
    }
}

fn run(p: Params, input: &dyn Input, notify: &Notify, stop: &AtomicBool) {
    let begin = Instant::now() + p.delay;
    let mut stopped = false;
    while !stopped {
        let left = begin.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        notify(Event::Status(format!("Starting in {}s...", left.as_secs_f64().ceil())));
        stopped = wait_until(Instant::now() + left.min(Duration::from_millis(100)), stop);
    }

    log::info(format!(
        "Run started: button={}, interval={} ms, hold={} ms, delay={} ms, duration={}",
        BUTTONS[p.button],
        p.interval.as_millis(),
        p.hold.as_millis(),
        p.delay.as_millis(),
        if p.duration.is_zero() { "unlimited".into() } else { format!("{} ms", p.duration.as_millis()) }
    ));
    if p.hold >= p.interval {
        log::warn("Hold time is not shorter than the interval; effective rate is lower than set.");
    }

    let start = Instant::now();
    let end = (!p.duration.is_zero()).then(|| start + p.duration);
    let (mut clicks, mut reason, mut error) = (0u64, "user", None);
    let mut active = Duration::ZERO;
    if !stopped && !stop.load(Ordering::Relaxed) {
        notify(Event::ClickingStarted(start));
        notify(Event::Status("Clicking...".into()));
        let mut last_status = start;
        let mut next = start;
        loop {
            if end.is_some_and(|e| Instant::now() >= e) {
                reason = "duration limit";
                break;
            }
            if let Err(e) = input.button(p.button, true) {
                log::error(format!("Button down failed: {e}, foreground: {}", input.foreground()));
                error = Some(e);
                reason = "error";
                break;
            }
            let pressed = Pressed(input, p.button);
            wait_until(Instant::now() + p.hold, stop);
            drop(pressed);
            clicks += 1;
            if clicks == 1 {
                log::info(format!("First click sent OK, foreground: {}", input.foreground()));
            } else if clicks % 500 == 0 {
                log::info(format!("{clicks} clicks sent, foreground: {}", input.foreground()));
            }
            let now = Instant::now();
            if clicks == 1 || now - last_status >= Duration::from_millis(100) {
                last_status = now;
                notify(Event::Status(format!("Clicking... {clicks} click{}", if clicks == 1 { "" } else { "s" })));
            }
            // Count from the planned time, so small delays don't add up. Never closer than 1 ms, and no catching up.
            next = (next + p.interval).max(now + Duration::from_millis(1));
            if wait_until(end.map_or(next, |e| next.min(e)), stop) {
                break;
            }
        }
        active = start.elapsed();
    }
    log::info(format!("Run ended: {clicks} clicks in {:.1} s, stopped by {reason}", active.as_secs_f64()));
    let status = error.unwrap_or_else(|| format!("Stopped ({clicks} click{})", if clicks == 1 { "" } else { "s" }));
    notify(Event::Finished { status, active });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Fake {
        events: Mutex<Vec<(bool, Instant)>>,
        fail_after: Option<usize>,
    }
    impl Input for Fake {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn prepare(self: Arc<Self>, _: String, _: Notify) {}
        fn button(&self, _: usize, down: bool) -> Result<(), String> {
            let mut e = self.events.lock().unwrap();
            if down && self.fail_after.is_some_and(|n| e.len() >= n * 2) {
                return Err("refused".into());
            }
            e.push((down, Instant::now()));
            Ok(())
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// Runs until it ends by itself, or stops it after `stop_after`. Returns the presses/releases and the final status.
    fn go(p: Params, fail_after: Option<usize>, stop_after: Option<Duration>) -> (Vec<(bool, Instant)>, String, Duration) {
        let fake = Arc::new(Fake { fail_after, ..Default::default() });
        let result = Arc::new(Mutex::new(None));
        let r = result.clone();
        let notify: Notify = Arc::new(move |e| {
            if let Event::Finished { status, active } = e {
                *r.lock().unwrap() = Some((status, active));
            }
        });
        let c = Clicker::start(p, fake.clone(), notify);
        match stop_after {
            Some(d) => thread::sleep(d),
            None => while result.lock().unwrap().is_none() { thread::sleep(ms(5)) },
        }
        drop(c);
        let (status, active) = result.lock().unwrap().take().unwrap();
        let events = fake.events.lock().unwrap().clone();
        (events, status, active)
    }

    fn balanced(e: &[(bool, Instant)]) -> bool {
        e.iter().enumerate().all(|(i, x)| x.0 == (i % 2 == 0)) && e.len() % 2 == 0
    }

    const P: Params = Params { interval: Duration::from_millis(50), delay: Duration::ZERO, duration: Duration::from_millis(500), hold: Duration::from_millis(10), button: 0 };

    #[test]
    fn keeps_the_rate_and_stops_after_the_duration() {
        let (e, status, active) = go(P, None, None);
        assert!(balanced(&e));
        assert_eq!(status, "Stopped (10 clicks)");
        assert!(active >= ms(500) && active < ms(600), "{active:?}");
        assert!(e[1].1 - e[0].1 >= ms(10));
    }

    #[test]
    fn stops_quickly_and_releases_during_a_long_hold() {
        let t = Instant::now();
        let (e, _, _) = go(Params { hold: ms(1000), interval: ms(5000), ..P }, None, Some(ms(100)));
        assert!(t.elapsed() < ms(300));
        assert!(balanced(&e) && e.len() == 2);
    }

    #[test]
    fn duration_is_exact_with_a_long_interval() {
        let (e, _, active) = go(Params { interval: ms(60_000), duration: ms(200), ..P }, None, None);
        assert!(e.len() == 2 && active < ms(300));
    }

    #[test]
    fn stop_during_the_delay_sends_nothing() {
        let (e, status, active) = go(Params { delay: ms(5000), ..P }, None, Some(ms(60)));
        assert!(e.is_empty() && active.is_zero());
        assert_eq!(status, "Stopped (0 clicks)");
    }

    #[test]
    fn a_refused_click_ends_the_run() {
        let (e, status, _) = go(P, Some(3), None);
        assert!(balanced(&e) && e.len() == 6);
        assert_eq!(status, "refused");
    }
}
