// Small-grid cell contracts, anchored at 48×12. Zero pairs omit a variant.
// Rust injects by id so old projects' copied Lua needs no upgrade or migration.
pub(super) const BUILTIN: &[(&str, [(u32, u32); 4])] = &[
    ("clock.card", [(6, 2), (8, 3), (12, 3), (16, 4)]),
    ("clock.analog", [(2, 2), (4, 4), (6, 6), (8, 8)]),
    ("weather.current", [(4, 4), (5, 8), (6, 10), (8, 12)]),
    ("calendar.month", [(0, 0), (5, 5), (6, 6), (8, 8)]),
    ("cpu.card", [(4, 2), (6, 3), (10, 5), (12, 7)]),
    ("memory.card", [(4, 2), (6, 3), (10, 5), (12, 7)]),
    ("media.now_playing", [(6, 2), (12, 3), (16, 4), (20, 5)]),
    ("media.lyrics", [(0, 0), (4, 6), (5, 9), (6, 12)]),
    ("audio.spectrum", [(4, 2), (6, 4), (8, 6), (10, 8)]),
    ("agent.card", [(0, 0), (8, 3), (12, 5), (16, 7)]),
    ("usage.subscription", [(0, 0), (6, 6), (8, 8), (10, 10)]),
    ("pet.dsh", [(0, 0), (5, 5), (7, 7), (9, 9)]),
    ("external.text", [(4, 1), (6, 2), (8, 3), (10, 4)]),
    ("external.number", [(3, 2), (4, 3), (6, 4), (8, 6)]),
    ("external.badge", [(2, 1), (3, 2), (4, 3), (6, 4)]),
    ("external.progress", [(4, 1), (6, 2), (8, 3), (10, 4)]),
    ("basic.text", [(4, 2), (6, 3), (8, 5), (10, 7)]),
];
