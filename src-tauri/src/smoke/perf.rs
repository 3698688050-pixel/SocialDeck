//! Test-only timing. The driver touches the local rail, never a platform document.
use super::{wait, Control, Host, Phase, Site};
use std::{
    io::Write,
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use tauri::Manager;

pub fn mark_startup(stage: &str) {
    if let Ok(value) = std::env::var("SOCIALDECK_PERF") {
        let start: u128 = value.parse().unwrap();
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        println!("PERF {stage}_ms={}", now.saturating_sub(start));
    }
}

fn query(rail: &crate::View, js: &str) -> String {
    let (tx, rx) = mpsc::channel();
    rail.eval_with_callback(js, move |result| {
        let _ = tx.send(result);
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(10))
        .expect("local rail did not answer")
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let rail = host.get_webview("shell").unwrap();
    for site in Site::ALL {
        if site != Site::Whatsapp {
            c.choose(site, false).unwrap();
        }
        wait(c, 25, |r| r.active == Some(site));
    }
    let loaded = wait(c, 65, |r| {
        r.phases
            .iter()
            .all(|p| !matches!(p, None | Some(Phase::Creating | Phase::Loading)))
    });
    println!(
        "PERF phases={:?} size={} scale={}",
        loaded.phases,
        loaded.width,
        host.scale_factor().unwrap()
    );
    if !loaded
        .phases
        .iter()
        .all(|phase| *phase == Some(Phase::Ready))
    {
        println!("PERF incomplete navigation, do not compare against fully loaded runs");
    }
    thread::sleep(Duration::from_secs(3));
    // Timestamp from a local React click until the matching Rust-confirmed selection
    // is committed to the DOM. The driver's sleep and inspection are outside the interval.
    let marker = query(
        &rail,
        r#"(() => {
      const buttons = Array.from(document.querySelectorAll('button.site-button'));
      if (buttons.length !== 4 || buttons[3].ariaPressed !== 'true') return false;
      window.measureOne = i => {
        const button = buttons[i % 4];
        if (button.ariaPressed === 'true') throw Error('duplicate selection');
        window.result = null;
        const watch = new MutationObserver(() => {
          if (button.ariaPressed === 'true') {
            window.result = performance.now() - start;
            watch.disconnect();
          }
        });
        watch.observe(button, {attributes:true, attributeFilter:['aria-pressed']});
        const start = performance.now();
        button.click();
      };
      return true;
    })()"#,
    );
    assert_eq!(marker, "true");
    let measure = |i: usize| {
        let start = Instant::now();
        rail.eval(format!("window.measureOne({i})")).unwrap();
        thread::sleep(Duration::from_millis(35));
        let elapsed = loop {
            let raw = query(&rail, "window.result");
            if let Ok(value) = raw.parse::<f64>() {
                break value;
            }
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "selection {i} timed out"
            );
            thread::sleep(Duration::from_millis(5));
        };
        let state = wait(c, 4, |r| r.active == Some(Site::ALL[i % 4]));
        assert_eq!(state.ids, loaded.ids);
        assert!(!state.low_memory[i % 4]);
        elapsed
    };
    let mut values: Vec<f64> = (0..200).map(measure).collect();
    values.sort_by(f64::total_cmp);
    println!(
        "PERF n={} median_ms={:.2} p95_ms={:.2} max_ms={:.2} over_200={}",
        values.len(),
        (values[99] + values[100]) / 2.,
        values[189],
        values[199],
        values.iter().filter(|v| **v > 200.).count()
    );
    println!("PERF idle");
    std::io::stdout().flush().unwrap();
    let mut done = String::new();
    std::io::stdin().read_line(&mut done).unwrap();
    assert_eq!(done.trim(), "done");
    let final_state = wait(c, 5, |r| r.active == Some(Site::Telegram));
    println!(
        "PERF final={:?} low_memory={:?}",
        final_state.phases, final_state.low_memory
    );
    assert!(!final_state.low_memory[Site::Telegram as usize]);
    let recovery: Vec<f64> = (0..4).map(measure).collect();
    println!("PERF resume_ms={recovery:.2?}");
}
