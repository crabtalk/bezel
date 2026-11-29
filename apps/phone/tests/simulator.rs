//! bezel's iOS behaviours end to end, in a simulator, through real touches.
//!
//! Each test builds an app with `tools/ios/run.sh`, launches it with
//! `BEZEL_AUTOMATION` set so it reports what it shows
//! (`ui::automation::report`), touches its controls by name through `idb`, and
//! waits for the report to show the outcome.
//!
//! Ignored by default. Run on a Mac with Xcode's iOS simulator,
//! `idb_companion` and `idb`, and the `aarch64-apple-ios-sim` target:
//!
//! ```sh
//! cargo test -p phone --test simulator -- --ignored --test-threads 1
//! ```
//!
//! iOS's back swipe from the screen edge is not covered: `idb`'s synthesized
//! swipes do not start UIKit's edge recognizer.
//!
//! `$IOS_SIMULATOR` names the simulator (a UDID); without it the first
//! available iPhone is booted. `$IDB` names the `idb` client; without it the
//! one on `PATH`, then pip's user install.

#![cfg(target_os = "macos")]

use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// What starts each report line; `ui::automation::REPORT_PREFIX`.
const PREFIX: &str = "bezel-automation ";

/// How long an outcome has to show.
const PATIENCE: Duration = Duration::from_secs(15);

/// One app running in a simulator, reporting what it shows.
struct Launched {
    device: String,
    bundle: String,
    log: PathBuf,
    console: Child,
}

impl Launched {
    /// Builds `package` for the simulator, and launches it there fresh.
    fn new(package: &str) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let device = device();
        let built = Command::new(root.join("tools/ios/run.sh"))
            .arg(package)
            .current_dir(&root)
            .stderr(Stdio::inherit())
            .output()
            .expect("run tools/ios/run.sh");
        assert!(built.status.success(), "building {package} failed");
        let app = String::from_utf8(built.stdout).unwrap();
        let app = app.lines().last().expect("run.sh prints the bundle").trim();
        run(
            Command::new("xcrun").args(["simctl", "boot", &device]),
            false,
        );
        run(
            Command::new("xcrun").args(["simctl", "bootstatus", &device, "-b"]),
            true,
        );
        run(
            Command::new("xcrun").args(["simctl", "install", &device, app]),
            true,
        );
        let bundle = format!("dev.bezel.{package}");
        let log = std::env::temp_dir().join(format!("bezel-{package}-{}.log", std::process::id()));
        let console = Command::new("xcrun")
            .args([
                "simctl",
                "launch",
                "--console-pty",
                "--terminate-running-process",
                &device,
                &bundle,
            ])
            .env("SIMCTL_CHILD_BEZEL_AUTOMATION", "1")
            .stdout(fs::File::create(&log).unwrap())
            .stderr(Stdio::null())
            .spawn()
            .expect("launch in the simulator");
        let launched = Self {
            device,
            bundle,
            log,
            console,
        };
        launched.wait("the first report", |_| true);
        launched
    }

    /// The last report, once there is one.
    fn state(&self) -> Option<Value> {
        let log = fs::read_to_string(&self.log).ok()?;
        let line = log
            .lines()
            .rev()
            .find_map(|line| line.split_once(PREFIX))?
            .1;
        serde_json::from_str(line).ok()
    }

    /// The first report `holds` answers true for, within [`PATIENCE`].
    fn wait(&self, what: &str, holds: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let state = self.state();
            if let Some(state) = state.as_ref().filter(|state| holds(state)) {
                return state.clone();
            }
            assert!(
                started.elapsed() < PATIENCE,
                "waited for {what}; last report: {state:#?}"
            );
            thread::sleep(Duration::from_millis(100));
        }
    }

    /// Where the control called `name` is now, as a point at its centre.
    fn centre(&self, name: &str) -> (f64, f64) {
        let state = self.wait(&format!("a control called {name:?}"), |state| {
            control(state, name).is_some()
        });
        let bounds = &control(&state, name).unwrap()["bounds"];
        let at = |i: usize| bounds[i].as_f64().unwrap();
        // idb takes whole points.
        ((at(0) + at(2) / 2.).round(), (at(1) + at(3) / 2.).round())
    }

    fn tap(&self, name: &str) {
        let (x, y) = self.centre(name);
        self.idb(&["ui", "tap", &x.to_string(), &y.to_string()]);
    }

    fn long_press(&self, name: &str) {
        let (x, y) = self.centre(name);
        self.idb(&[
            "ui",
            "tap",
            "--duration",
            "1.0",
            &x.to_string(),
            &y.to_string(),
        ]);
    }

    fn idb(&self, args: &[&str]) {
        run(
            Command::new(idb())
                .args(args)
                .args(["--udid", &self.device]),
            true,
        );
    }
}

impl Drop for Launched {
    fn drop(&mut self) {
        let _ = Command::new("xcrun")
            .args(["simctl", "terminate", &self.device, &self.bundle])
            .output();
        let _ = self.console.kill();
        let _ = fs::remove_file(&self.log);
    }
}

/// The control called `name` in a report.
fn control<'a>(state: &'a Value, name: &str) -> Option<&'a Value> {
    state["controls"]
        .as_array()?
        .iter()
        .find(|control| control["name"] == name)
}

/// The simulator to run in: `$IOS_SIMULATOR`, or the first available iPhone.
fn device() -> String {
    if let Ok(device) = std::env::var("IOS_SIMULATOR") {
        return device;
    }
    let listed = Command::new("xcrun")
        .args(["simctl", "list", "devices", "available", "-j"])
        .output()
        .expect("list simulators");
    let listed: Value = serde_json::from_slice(&listed.stdout).unwrap();
    listed["devices"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(runtime, _)| runtime.contains("iOS"))
        .flat_map(|(_, devices)| devices.as_array().unwrap())
        .find(|device| device["name"].as_str().unwrap().contains("iPhone"))
        .and_then(|device| device["udid"].as_str())
        .expect("an available iPhone simulator")
        .to_owned()
}

/// The `idb` client: `$IDB`, the one on `PATH`, or pip's user install.
fn idb() -> PathBuf {
    if let Some(idb) = std::env::var_os("IDB") {
        return idb.into();
    }
    if Command::new("idb").arg("--help").output().is_ok() {
        return "idb".into();
    }
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    fs::read_dir(home.join("Library/Python"))
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|python| python.path().join("bin/idb"))
        .find(|idb| idb.exists())
        .expect("idb: install fb-idb, or set $IDB")
}

fn run(command: &mut Command, checked: bool) {
    let output = command.output().expect("run a simulator command");
    assert!(
        !checked || output.status.success(),
        "{command:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn hello_answers_taps() {
    let hello = Launched::new("hello");
    hello.tap("Click me");
    hello.wait("one click", |state| {
        control(state, "clicked 1 times").is_some()
    });
    hello.tap("Dark appearance");
    hello.wait("the switch on", |state| {
        control(state, "Dark appearance").is_some_and(|switch| switch["toggled"] == "True")
    });
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn controls_take_the_ios_height_and_a_switch_pins_the_appearance() {
    let phone = Launched::new("phone");
    let state = phone.wait("the list", |state| control(state, "Count").is_some());
    assert_eq!(control(&state, "Count").unwrap()["bounds"][3], 34.0);
    phone.tap("Count");
    phone.wait("one click", |state| {
        control(state, "clicked 1 times").is_some()
    });
    phone.tap("Dark appearance");
    phone.wait("dark, pinned", |state| state["appearance"] == "Dark");
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn a_long_press_opens_the_menu() {
    let phone = Launched::new("phone");
    phone.long_press("Menu target");
    phone.wait("the menu", |state| control(state, "Copy").is_some());
    phone.tap("Copy");
    phone.wait("Copy chosen", |state| {
        control(state, "chose Copy").is_some()
    });
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn a_compact_split_shows_one_pane_at_a_time() {
    let phone = Launched::new("phone");
    let state = phone.wait("the list", |state| control(state, "Count").is_some());
    assert!(control(&state, "Detail pane").is_none());
    phone.tap("Open detail");
    let state = phone.wait("the detail", |state| {
        control(state, "Detail pane").is_some()
    });
    assert!(control(&state, "Count").is_none());
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn content_stays_inside_the_safe_area() {
    let phone = Launched::new("phone");
    let state = phone.wait("the list", |state| control(state, "Count").is_some());
    let (top, bottom) = (
        state["insets"][0].as_f64().unwrap(),
        state["insets"][2].as_f64().unwrap(),
    );
    let height = state["size"][1].as_f64().unwrap();
    assert!(top > 0. && bottom > 0., "an iPhone has insets: {state:#?}");
    for control in state["controls"].as_array().unwrap() {
        let bounds = &control["bounds"];
        let (y, h) = (bounds[1].as_f64().unwrap(), bounds[3].as_f64().unwrap());
        assert!(
            y >= top && y + h <= height - bottom,
            "{} lies outside the safe area",
            control["name"]
        );
    }
}

#[test]
#[ignore = "needs an iOS simulator and idb"]
fn the_detail_is_on_glass_and_the_browser_says_it_cannot_run() {
    let phone = Launched::new("phone");
    phone.tap("Open detail");
    let state = phone.wait("the detail on glass", |state| {
        control(state, "Detail pane").is_some() && state["backdrops"].as_u64() > Some(0)
    });
    let browser = state["controls"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|control| {
            control["name"]
                .as_str()
                .filter(|name| name.starts_with("browser:"))
        })
        .expect("the browser's status");
    assert!(
        browser.contains("not supported"),
        "the browser should say it cannot run: {browser}"
    );
}
