use aae_native_ui::shell::{Scene, View};
fn go(v: &mut View, name: &str) {
    while v.modal_tick() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let c = aae_native_ui::render_view(1600, 900, 1.6, v);
    std::fs::write(
        format!("/tmp/n-{name}.png"),
        aae_native_ui::encode_png(1600, 900, &c.to_rgba()),
    )
    .unwrap();
}
fn main() {
    let mut v = View::demo(Scene::Multitrack);
    v.tracks.clear();
    for (i, level) in [0.6f32, 0.04].iter().enumerate() {
        let tone: Vec<f32> = (0..48_000 * 4)
            .flat_map(|n| {
                let s = (n as f32 * 60.0 * std::f32::consts::TAU / 48_000.0).sin()
                    * level
                    * (0.2 + 0.8 * ((n as f32 / 9000.0).sin().abs().powi(4)));
                [s, s]
            })
            .collect();
        let name = format!("tone{i}.wav");
        let wave = aae_native_ui::waveedit::wave_data(&name, &tone, 48_000, 2);
        v.playhead = 0.0;
        v.insert_audio(true, wave, Some((tone.into(), 48_000)));
    }
    v.selected_clip = None;
    v.mt_selection = None;
    v.choose("Effects > Loudness Match...", 1600.0, 900.0);
    go(&mut v, "match");
    for (i, t) in [
        "Frequency Analysis...",
        "Amplitude Statistics...",
        "Histogram...",
        "Find Problems (Clicks, Clipping, Hum)...",
    ]
    .iter()
    .enumerate()
    {
        v.modal_act("close");
        v.choose(&format!("Analysis > {t}"), 1600.0, 900.0);
        go(&mut v, &format!("an{i}"));
    }
}
