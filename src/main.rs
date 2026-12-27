mod engine;

use engine::rhythm::{Chart, Note, TimingWindows};

fn main() {
    // A three-note smoke demo of the rhythm judgement core.
    // Real input/audio/rendering will feed the same API later.
    let mut chart = Chart::new(
        vec![
            Note { lane: 0, time_ms: 1_000 },
            Note { lane: 1, time_ms: 1_500 },
            Note { lane: 0, time_ms: 2_000 },
        ],
        TimingWindows::default(),
    );

    for (lane, time_ms) in [(0, 990), (1, 1_560)] {
        if let Some(hit) = chart.hit(lane, time_ms) {
            println!(
                "lane {} at {}ms: {:?} ({:+}ms)",
                lane, time_ms, hit.judgement, hit.error_ms
            );
        }
    }
    chart.sweep_misses(3_000);
    println!(
        "score {} | max combo {} | perfect {} great {} good {} miss {}",
        chart.state.score,
        chart.state.max_combo,
        chart.state.perfect,
        chart.state.great,
        chart.state.good,
        chart.state.miss
    );
}
