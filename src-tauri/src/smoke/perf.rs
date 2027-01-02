//! Test-only timing. The driver touches the local rail, never a platform document.
use super::{wait, Control, Host, Phase, Site};
use std::{
    io::Write,
    sync::mpsc,
    thread,
    time::{Duration, Instant, SystemTime},
};
use tauri::Manager;

const SWITCH_THRESHOLD_MS: f64 = 200.0;

// Exercise the real manager and WebView controllers against isolated loopback documents.
pub(super) fn gmail(c: &Control) {
    use crate::Event;
    assert!(super::local_url(Site::X).is_some());
    for site in Site::SOCIAL {
        if site != Site::Whatsapp {
            c.choose(site, false).unwrap();
        }
        wait(c, 30, |r| {
            r.active == Some(site) && r.phases[site as usize] == Some(Phase::Ready)
        });
    }
    let switch = |open| {
        let (tx, rx) = mpsc::channel();
        let start = Instant::now();
        c.send(if open {
            Event::OpenMail(tx)
        } else {
            Event::CloseMail(tx)
        })
        .unwrap();
        rx.recv_timeout(Duration::from_secs(20)).unwrap().unwrap();
        start.elapsed().as_secs_f64() * 1000.0
    };
    let visible = |r: &super::Report| {
        r.embedded_webmail.as_ref().is_some_and(|(_, v)| *v) && r.mail_ready.is_some()
    };
    println!("MAIL cold_ms={:.3}", switch(true));
    let id = wait(c, 15, visible).mail_ready;
    let compact = std::env::var("SOCIALDECK_COMPACT").as_deref() == Ok("1");
    for _ in 0..20 {
        switch(false);
        wait(c, 5, |r| {
            r.panel == super::Panel::Rail && r.mail_ready == id
        });
        thread::sleep(Duration::from_millis(100));
        println!("MAIL warm_ms={:.3}", switch(true));
        assert_eq!(wait(c, 5, visible).mail_ready, id);
        thread::sleep(Duration::from_millis(100));
    }
    for panel in ["gmail", "rail"] {
        if panel == "rail" {
            switch(false);
        }
        println!("MAIL idle={panel}");
        std::io::stdout().flush().unwrap();
        thread::sleep(Duration::from_secs(23));
        let state = wait(c, 5, |r| r.mail_ready == id);
        assert_eq!(
            state.ids.iter().flatten().count(),
            if compact { 1 } else { 4 }
        );
        assert!(state.ids[Site::Telegram as usize].is_some());
        println!("MAIL {panel}_tabs={}", state.ids.iter().flatten().count());
    }
    println!("MAIL resume_ms={:.3}", switch(true));
    assert_eq!(wait(c, 5, visible).mail_ready, id);
    switch(false);
    c.choose(Site::Whatsapp, false).unwrap();
    wait(c, 30, |r| {
        r.active == Some(Site::Whatsapp) && r.phases[Site::Whatsapp as usize] == Some(Phase::Ready)
    });
    println!("MAIL restored=1");
}

pub(super) fn validate_loaded(phases: &[Option<Phase>]) -> Result<(), String> {
    if [Site::SOCIAL.len(), Site::COUNT].contains(&phases.len())
        && phases.iter().all(|phase| *phase == Some(Phase::Ready))
    {
        Ok(())
    } else {
        Err(format!("PERF invalid run: not all sites Ready: {phases:?}"))
    }
}

pub(super) fn validate_latencies(
    values: &[f64],
    expected: usize,
    label: &str,
) -> Result<(), String> {
    if values.len() != expected {
        return Err(format!(
            "PERF failed: expected {expected} {label} samples, got {}",
            values.len()
        ));
    }
    if values.iter().any(|value| value.is_nan()) {
        return Err(format!("PERF failed: invalid NaN in {label} samples"));
    }
    let over = values
        .iter()
        .filter(|value| **value > SWITCH_THRESHOLD_MS)
        .count();
    if over > 0 {
        let max = values.iter().copied().fold(0.0_f64, f64::max);
        return Err(format!(
            "PERF failed: {over} {label} switch(es) exceeded {SWITCH_THRESHOLD_MS} ms (max={max:.2})"
        ));
    }
    Ok(())
}

// Measure actual manager work separately from optimistic feedback and IPC inspection.
static NATIVE: std::sync::Mutex<Option<Vec<Duration>>> = std::sync::Mutex::new(None);

pub fn record_switch(elapsed: Duration) {
    if let Some(samples) = NATIVE.lock().unwrap().as_mut() {
        samples.push(elapsed);
    }
}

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

pub(super) fn query(rail: &crate::View, js: &str) -> String {
    let (tx, rx) = mpsc::channel();
    rail.eval_with_callback(js, move |result| {
        let _ = tx.send(result);
    })
    .unwrap();
    rx.recv_timeout(Duration::from_secs(10))
        .expect("local rail did not answer")
}

// Local shell only. Await every IPC response before measuring the next one.
fn startup_probe(host: &Host, c: &Control, rail: &crate::View) {
    assert!(super::local_url(Site::Whatsapp).is_some());
    wait(c, 30, |r| {
        r.active == Some(Site::Whatsapp) && r.phases[Site::Whatsapp as usize] == Some(Phase::Ready)
    });
    assert!(host.get_webview("shared-warmup").is_none());
    rail.eval(
        r#"(async () => {
        const samples = [];
        for (let i = 0; i < 30; i++) {
            const start = performance.now();
            const prefs = await window.__TAURI_INTERNALS__.invoke('get_preferences');
            if (!prefs.theme) throw Error('no theme');
            samples.push(performance.now() - start);
        }
        window.ipcSamples = samples;
    })()"#,
    )
    .unwrap();
    let started = Instant::now();
    loop {
        let raw = query(rail, "window.ipcSamples");
        if raw.starts_with('[') {
            assert_eq!(serde_json::from_str::<Vec<f64>>(&raw).unwrap().len(), 30);
            println!("PERF preferences_ms={raw}");
            return;
        }
        assert!(started.elapsed() < Duration::from_secs(10), "IPC timeout");
        thread::sleep(Duration::from_millis(15));
    }
}

pub(super) fn exercise(host: &Host, c: &Control) {
    let rail = host.get_webview("shell").unwrap();
    if std::env::args().any(|s| s == "startup-probe") {
        return startup_probe(host, c, &rail);
    }
    let sites: &[Site] = match std::env::var("SOCIALDECK_PERF_MUSE").as_deref() {
        Ok("1") => &Site::ALL,
        _ => &Site::SOCIAL,
    };
    let count = sites.len();
    let last = sites[count - 1];
    for &site in sites {
        if site != Site::Whatsapp {
            c.choose(site, false).unwrap();
        }
        wait(c, 55, |r| {
            r.active == Some(site)
                && !matches!(
                    r.phases[site as usize],
                    None | Some(Phase::Creating | Phase::Loading)
                )
        });
    }
    let loaded = wait(c, 5, |r| {
        r.phases[..count]
            .iter()
            .all(|p| !matches!(p, None | Some(Phase::Creating | Phase::Loading)))
    });
    let mut loaded = loaded;
    if validate_loaded(&loaded.phases[..count]).is_err() {
        println!("PERF initial_phases={:?}", loaded.phases);
        for &site in sites {
            let index = site as usize;
            if loaded.phases[index] != Some(Phase::Ready) {
                c.choose(site, true).unwrap();
                let retried = wait(c, 60, |r| {
                    r.active == Some(site)
                        && r.ids[index] != loaded.ids[index]
                        && !matches!(
                            r.phases[index],
                            None | Some(Phase::Creating | Phase::Loading)
                        )
                });
                println!("PERF retry={site:?} phase={:?}", retried.phases[index]);
                loaded = retried;
            }
        }
        if loaded.active != Some(last) {
            c.choose(last, false).unwrap();
            loaded = wait(c, 10, |r| r.active == Some(last));
        }
    }
    println!(
        "PERF phases={:?} size={} scale={}",
        &loaded.phases[..count],
        loaded.width,
        host.scale_factor().unwrap()
    );
    std::io::stdout().flush().unwrap();
    if let Err(err) = validate_loaded(&loaded.phases[..count]) {
        panic!("{err}");
    }
    thread::sleep(Duration::from_secs(3));
    // aria-pressed is optimistic; switch_present below includes native confirmation.
    rail.eval(format!("window.benchmarkSiteCount = {count}"))
        .unwrap();
    let marker = query(
        &rail,
        r#"(() => {
      const buttons = Array.from(document.querySelectorAll('button.site-button:not(.mail)')).slice(0, window.benchmarkSiteCount);
      if (buttons.length !== window.benchmarkSiteCount || buttons.at(-1).ariaPressed !== 'true') return false;
      window.measureOne = i => {
        const button = buttons[i % buttons.length];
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
        let state = {
            let deadline = Instant::now();
            loop {
                let (tx, rx) = mpsc::channel();
                c.send(crate::Event::Inspect(tx)).unwrap();
                let report = rx.recv_timeout(Duration::from_secs(5)).unwrap();
                if report.active == Some(sites[i % count]) {
                    break report;
                }
                assert!(
                    deadline.elapsed() < Duration::from_secs(4),
                    "selection state timeout"
                );
                thread::sleep(Duration::from_millis(1));
            }
        };
        assert_eq!(state.ids, loaded.ids);
        assert!(!state.low_memory[i % count]);
        (elapsed, start.elapsed().as_secs_f64() * 1000.0)
    };
    let mut values: Vec<f64> = Vec::with_capacity(200);
    let mut present: Vec<f64> = Vec::with_capacity(200);
    *NATIVE.lock().unwrap() = Some(Vec::with_capacity(200));
    for i in 0..200 {
        let (input, shown) = measure(i);
        values.push(input);
        present.push(shown);
    }
    let mut native = NATIVE.lock().unwrap().take().unwrap();
    assert_eq!(native.len(), 200);
    native.sort_unstable();
    println!(
        "PERF native_us median={} p95={} max={}",
        ((native[99] + native[100]) / 2).as_micros(),
        native[189].as_micros(),
        native[199].as_micros()
    );
    values.sort_by(f64::total_cmp);
    println!(
        "PERF n={} median_ms={:.2} p95_ms={:.2} max_ms={:.2} over_200={}",
        values.len(),
        (values[99] + values[100]) / 2.,
        values[189],
        values[199],
        values.iter().filter(|v| **v > 200.).count()
    );
    std::io::stdout().flush().unwrap();
    present.sort_by(f64::total_cmp);
    println!(
        "PERF switch_present n={} median_ms={:.2} p95_ms={:.2} max_ms={:.2}",
        present.len(),
        (present[99] + present[100]) / 2.,
        present[189],
        present[199],
    );
    std::io::stdout().flush().unwrap();
    if let Err(err) = validate_latencies(&values, 200, "switch") {
        panic!("{err}");
    }
    println!("PERF idle");
    std::io::stdout().flush().unwrap();
    let mut done = String::new();
    std::io::stdin().read_line(&mut done).unwrap();
    assert_eq!(done.trim(), "done");
    let final_state = wait(c, 5, |r| r.active == Some(last));
    println!(
        "PERF final={:?} low_memory={:?}",
        &final_state.phases[..count],
        &final_state.low_memory[..count]
    );
    std::io::stdout().flush().unwrap();
    if let Err(err) = validate_loaded(&final_state.phases[..count]) {
        panic!("{err}");
    }
    assert!(!final_state.low_memory[last as usize]);
    let recovery: Vec<f64> = (0..count).map(|i| measure(i).0).collect();
    println!("PERF resume_ms={recovery:.2?}");
    std::io::stdout().flush().unwrap();
    if let Err(err) = validate_latencies(&recovery, count, "resume") {
        panic!("{err}");
    }
    if std::env::var_os("SOCIALDECK_MEASURE_RELEASE").is_some() {
        use super::ui03::click_selector;
        click_selector(&rail, "settings", "button.settings-button");
        click_selector(&rail, "automatic release", ".memory-settings input");
        click_selector(&rail, "confirm", "[data-memory='confirm']");
        super::ui03::wait_until(
            &rail,
            10,
            "memory preference saved",
            "document.querySelector('.memory-settings input')?.checked",
        );
        click_selector(&rail, "back", "button.settings-back");
        let active = last as usize;
        let before = wait(c, 10, |r| r.panel == crate::model::Panel::Rail);
        assert_eq!(before.ids, loaded.ids);
        println!("PERF waiting_for_release");
        std::io::stdout().flush().unwrap();
        thread::sleep(Duration::from_secs(115));
        assert_eq!(wait(c, 3, |_| true).ids, loaded.ids);
        let after = wait(c, 20, |r| r.ids.iter().flatten().count() == 1);
        assert_eq!(after.ids[active], loaded.ids[active]);
        assert_eq!(after.phases[active], Some(Phase::Ready));
        println!("PERF released={}", count - 1);
        std::io::stdout().flush().unwrap();
        let mut sampled = String::new();
        std::io::stdin().read_line(&mut sampled).unwrap();
        assert_eq!(sampled.trim(), "sampled");
        c.choose(Site::Whatsapp, false).unwrap();
        let reopened = wait(c, 55, |r| {
            r.active == Some(Site::Whatsapp) && r.phases[0] == Some(Phase::Ready)
        });
        assert_ne!(reopened.ids[0], loaded.ids[0]);
        c.choose(last, false).unwrap();
        assert_eq!(
            wait(c, 8, |r| r.active == Some(last)).ids[active],
            loaded.ids[active]
        );
        println!("PERF reopened=whatsapp");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_incomplete_or_failed_navigation() {
        assert!(validate_loaded(&[Some(Phase::Ready); 4]).is_ok());
        assert!(validate_loaded(&[Some(Phase::Ready); Site::COUNT]).is_ok());
        assert!(validate_loaded(&[Some(Phase::Ready); 3]).is_err());
        for bad in [
            None,
            Some(Phase::Failed),
            Some(Phase::Timeout),
            Some(Phase::Partial),
            Some(Phase::Unresponsive),
        ] {
            assert!(validate_loaded(&[
                Some(Phase::Ready),
                bad,
                Some(Phase::Ready),
                Some(Phase::Ready),
            ])
            .is_err());
        }
    }

    #[test]
    fn rejects_latencies_over_threshold_or_wrong_count() {
        assert!(validate_latencies(&[12.0, 200.0, 18.5, 40.0], 4, "resume").is_ok());
        assert!(validate_latencies(&[12.0, 200.1, 18.5, 40.0], 4, "resume").is_err());
        assert!(validate_latencies(&[12.0, 18.5, 40.0], 4, "resume").is_err());
        assert!(validate_latencies(&[12.0, f64::NAN, 18.5, 40.0], 4, "resume").is_err());
    }
}
