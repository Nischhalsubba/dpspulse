
//! Native egui dashboard — entire NW Hub-style breakdown inside the exe.
//! No browser, no webview: Rust + egui painter, OpenUI light tokens, Inter.
use eframe::egui;
use nw_core::{powerdb, Aggregator, Encounter, EncounterClass, PlayerStats};
use std::collections::HashMap;

pub const BG: egui::Color32 = egui::Color32::from_rgb(250, 250, 250);
pub const SURFACE: egui::Color32 = egui::Color32::WHITE;
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(229, 229, 229);
pub const INK: egui::Color32 = egui::Color32::from_rgb(23, 23, 23);
pub const MUTED: egui::Color32 = egui::Color32::from_rgb(115, 115, 115);
pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(79, 70, 229);
pub const EMBER: egui::Color32 = egui::Color32::from_rgb(255, 110, 40);
pub const GOOD: egui::Color32 = egui::Color32::from_rgb(7, 148, 85);
pub const GOLD: egui::Color32 = egui::Color32::from_rgb(217, 119, 6);
pub const CA_BLUE: egui::Color32 = egui::Color32::from_rgb(2, 132, 199);

#[derive(Clone, Copy, PartialEq)]
pub enum Tab { Dashboard, Players, Encounters, Diagnostics }
#[derive(Clone, Copy, PartialEq)]
pub enum SegmentMode { Encounter, Boss, Min1, Min5, Min15, Session }
impl SegmentMode {
    pub fn label(self) -> &'static str {
        match self { Self::Encounter=>"Encounter (5s gap)", Self::Boss=>"Boss pull",
            Self::Min1=>"Time 1m", Self::Min5=>"Time 5m", Self::Min15=>"Time 15m", Self::Session=>"Session" }
    }
    fn window(self) -> Option<f64> {
        match self { Self::Min1=>Some(60.0), Self::Min5=>Some(300.0), Self::Min15=>Some(900.0), _=>None }
    }
}

pub struct DashState {
    pub tab: Tab,
    pub segment: SegmentMode,
    pub selected_player: Option<String>,
    pub split_pets: bool,
    textures: HashMap<String, Option<egui::TextureHandle>>,
}
impl Default for DashState {
    fn default() -> Self { Self { tab: Tab::Players, segment: SegmentMode::Encounter,
        selected_player: None, split_pets: false, textures: HashMap::new() } }
}

/// Owned snapshot cloned from the aggregator (lock held only for the clone).
pub struct Snap {
    pub players: Vec<PlayerStats>,
    pub encounters: Vec<Encounter>,
    pub parsed: u64, pub dropped: u64,
    pub types: Vec<(String, u64)>, pub flags: Vec<(String, u64)>,
    pub dropped_samples: Vec<String>,
    pub pets: Vec<((String, String), nw_core::PetStats)>,
    pub first_t: f64, pub last_t: f64,
}
impl Snap {
    pub fn from_agg(agg: &Aggregator) -> Self {
        let mut players: Vec<PlayerStats> = agg.sorted_players().into_iter().cloned().collect();
        players.retain(|p| p.damage > 0.0 || p.healing > 0.0);
        let mut types: Vec<_> = agg.types.iter().map(|(k, v)| (k.clone(), *v)).collect();
        types.sort_by(|a, b| b.1.cmp(&a.1));
        let mut flags: Vec<_> = agg.flags.iter().map(|(k, v)| (k.clone(), *v)).collect();
        flags.sort_by(|a, b| b.1.cmp(&a.1));
        let mut pets: Vec<_> = agg.pets.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        pets.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
        Self { players, encounters: agg.encounters(), parsed: agg.parsed, dropped: agg.dropped,
            types, flags, dropped_samples: agg.dropped_samples.clone(), pets,
            first_t: agg.first_t, last_t: agg.last_t }
    }
    pub fn party_damage(&self) -> f64 { self.players.iter().map(|p| p.damage).sum() }
    pub fn combat_time(&self) -> f64 {
        let enc: f64 = self.encounters.iter().map(|e| e.duration()).sum();
        if enc > 0.0 { return enc; }
        // Dummy-only / no closed encounter yet: fall back to active span so
        // Combat DPS is never 0 while damage exists (screenshot bug).
        let span = self.players.iter().map(|p| (p.last_t - p.first_t).max(0.0)).fold(0.0, f64::max);
        if span > 0.0 { span } else { (self.last_t - self.first_t).max(0.0) }
    }
    pub fn combat_dps(&self, damage: f64) -> f64 {
        let t = self.combat_time();
        if t > 0.0 { damage / t } else { 0.0 }
    }
}

pub fn fmt_short(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 { format!("{:.1}B", v / 1e9) }
    else if a >= 1e6 { format!("{:.1}M", v / 1e6) }
    else if a >= 1e3 { format!("{:.1}K", v / 1e3) }
    else { format!("{:.0}", v) }
}
pub fn fmt_full(v: f64) -> String {
    let s = format!("{:.0}", v.abs()); let mut o = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); }
        o.push(c);
    }
    if v < 0.0 { format!("-{o}") } else { o }
}
pub fn fmt_dur(s: f64) -> String {
    let s = s.max(0.0) as u64;
    if s >= 7200 { format!("{}h {}m", s / 3600, (s % 3600) / 60) }
    else if s >= 60 { format!("{}m {}s", s / 60, s % 60) }
    else { format!("{s}s") }
}
fn norm(s: &str) -> String { s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect() }
pub fn class_of(p: &PlayerStats) -> &'static str {
    let powers: Vec<(String, f64)> = p.power_stats.iter().map(|(n, s)| (n.clone(), s.damage)).collect();
    powerdb::class_for_powers(&powers)
}

fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
        png::ColorType::Rgb => buf[..w * h * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    Some(egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba))
}

impl DashState {
    fn icon(&mut self, ui: &mut egui::Ui, key: &str, size: f32) {
        if !self.textures.contains_key(key) {
            let tex = crate::icons::icon_png(key)
                .and_then(decode_png)
                .map(|img| ui.ctx().load_texture(key.to_string(), img, egui::TextureOptions::LINEAR));
            self.textures.insert(key.to_string(), tex);
        }
        match self.textures.get(key).and_then(|t| t.as_ref()) {
            Some(t) => { ui.add(egui::Image::new((t.id(), egui::vec2(size, size))).corner_radius(4)); }
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
                ui.painter().rect_filled(rect, 4.0, egui::Color32::from_rgb(238, 242, 255));
            }
        }
    }
    fn power_icon(&mut self, ui: &mut egui::Ui, power: &str) {
        let key = format!("powers-{}", norm(power));
        self.icon(ui, &key, 28.0);
    }
    fn class_icon(&mut self, ui: &mut egui::Ui, class: &str) {
        let key = format!("classes-{}", norm(class));
        self.icon(ui, &key, 28.0);
    }
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new().fill(SURFACE).corner_radius(16)
        .stroke(egui::Stroke::new(1.0_f32, BORDER))
        .inner_margin(egui::Margin::same(24)).show(ui, add);
}
fn heading(ui: &mut egui::Ui, t: &str) { ui.label(egui::RichText::new(t).size(16.0).strong().color(INK)); }
fn muted(ui: &mut egui::Ui, t: String) { ui.label(egui::RichText::new(t).size(11.0).color(MUTED)); }
fn bar(ui: &mut egui::Ui, frac: f64, color: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(40.0), 5.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 2.5, egui::Color32::from_rgb(238, 238, 238));
    let mut f = rect; f.set_width(rect.width() * frac.clamp(0.0, 1.0) as f32);
    p.rect_filled(f, 2.5, color);
}

/// Segment list: (label, start, end, damage, boss, idle_gap_before)
pub fn segments(snap: &Snap, mode: SegmentMode) -> Vec<(String, f64, f64, f64, bool, f64)> {
    let encs = &snap.encounters;
    if encs.is_empty() { return Vec::new(); }
    match mode {
        SegmentMode::Encounter | SegmentMode::Boss => {
            let mut out = Vec::new(); let mut prev_end: Option<f64> = None;
            for (i, e) in encs.iter().enumerate() {
                let boss = e.class == EncounterClass::Boss;
                if mode == SegmentMode::Boss && !boss { prev_end = Some(e.end); continue; }
                let gap = prev_end.map(|p| (e.start - p).max(0.0)).unwrap_or(0.0);
                let name = if e.extra > 0 { format!("#{} {} +{}", i + 1, e.top_target, e.extra) }
                           else { format!("#{} {}", i + 1, e.top_target) };
                out.push((name, e.start, e.end, e.damage, boss, gap));
                prev_end = Some(e.end);
            }
            out
        }
        SegmentMode::Session => vec![("Session".into(), encs[0].start,
            encs.last().unwrap().end, encs.iter().map(|e| e.damage).sum(),
            encs.iter().any(|e| e.class == EncounterClass::Boss), 0.0)],
        _ => {
            let w = mode.window().unwrap();
            let t0 = encs[0].start;
            let mut buckets: std::collections::BTreeMap<i64, (f64, f64, f64, bool)> = Default::default();
            for e in encs {
                let k = ((e.start - t0) / w).floor() as i64;
                let b = buckets.entry(k).or_insert((e.start, e.end, 0.0, false));
                b.0 = b.0.min(e.start); b.1 = b.1.max(e.end); b.2 += e.damage;
                b.3 |= e.class == EncounterClass::Boss;
            }
            let mut out = Vec::new(); let mut prev: Option<f64> = None;
            for (k, (s, e, d, boss)) in buckets {
                out.push((format!("{} window {}", mode.label(), k + 1), s, e, d, boss,
                    prev.map(|p| (s - p).max(0.0)).unwrap_or(0.0)));
                prev = Some(e);
            }
            out
        }
    }
}

pub fn tab_bar(ui: &mut egui::Ui, st: &mut DashState, snap: Option<&Snap>) {
    let (np, ne) = snap.map(|s| (s.players.len(), s.encounters.len())).unwrap_or((0, 0));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        for (tab, label) in [(Tab::Players, format!("Players ({np})")),
                             (Tab::Encounters, format!("Encounters ({ne})")),
                             (Tab::Diagnostics, "Diagnostics".to_string()),
                             (Tab::Dashboard, "Dashboard".to_string())] {
            let sel = st.tab == tab;
            let btn = egui::Button::new(egui::RichText::new(label).size(14.0).strong()
                .color(if sel { egui::Color32::WHITE } else { INK }))
                .fill(if sel { INK } else { SURFACE }).corner_radius(255)
                .stroke(egui::Stroke::new(1.0_f32, BORDER))
                .min_size(egui::vec2(0.0, 36.0));
            if ui.add(btn).clicked() { st.tab = tab; if tab != Tab::Players { st.selected_player = None; } }
        }
    });
}
pub fn show(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    match st.tab {
        Tab::Dashboard => dashboard(ui, st, snap, live_status),
        Tab::Players => {
            if let Some(name) = st.selected_player.clone() {
                if let Some(p) = snap.players.iter().find(|p| p.name == name).cloned() {
                    player_detail(ui, st, snap, &p);
                } else { st.selected_player = None; players(ui, st, snap); }
            } else { players(ui, st, snap); }
        }
        Tab::Encounters => encounters(ui, st, snap),
        Tab::Diagnostics => diagnostics(ui, snap),
    }
}

fn dashboard(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, live_status: &str) {
    let combat = snap.combat_time();
    let top_dps = snap.players.iter().map(|p| snap.combat_dps(p.damage))
        .fold(0.0, f64::max);
    let healing: f64 = snap.players.iter().map(|p| p.healing).sum();
    ui.columns(4, |cols| {
        for (i, (label, value, hint)) in [
            ("Party damage", fmt_short(snap.party_damage()), format!("{} players", snap.players.len())),
            ("Combat time", fmt_dur(combat), format!("{} encounters", snap.encounters.len())),
            ("Top Combat DPS", fmt_short(top_dps), "damage / encounter time".into()),
            ("Healing", fmt_short(healing), live_status.to_string()),
        ].iter().enumerate() {
            card(&mut cols[i], |ui| {
                muted(ui, label.to_string());
                ui.label(egui::RichText::new(value).size(26.0).strong().color(INK));
                muted(ui, hint.clone());
            });
        }
    });
    ui.add_space(16.0);
    if snap.players.is_empty() {
        card(ui, |ui| {
            heading(ui, "Waiting for combat");
            muted(ui, "Choose Log Folder, type /combatlog 1 in game, then fight — data appears here live, inside the app. No browser needed.".into());
        });
        return;
    }
    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            heading(ui, "Damage leaderboard");
            ui.add_space(6.0);
            let top = snap.players[0].damage.max(1.0);
            let party = snap.party_damage().max(1.0);
            for p in snap.players.iter().take(10) {
                let class = class_of(p);
                ui.horizontal(|ui| {
                    st.class_icon(ui, class);
                    if ui.add(egui::Button::new(egui::RichText::new(&p.name).size(13.0).strong().color(INK))
                        .frame(false)).clicked() {
                        st.selected_player = Some(p.name.clone()); st.tab = Tab::Players;
                    }
                    muted(ui, class.to_string());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{:.1}%", p.damage / party * 100.0));
                        ui.label(egui::RichText::new(fmt_short(p.damage)).size(13.0).strong());
                    });
                });
                bar(ui, p.damage / top, ACCENT);
                ui.add_space(4.0);
            }
        });
        card(&mut cols[1], |ui| {
            heading(ui, "Party DPS (5s buckets)");
            ui.add_space(6.0);
            party_graph(ui, snap);
            ui.add_space(8.0);
            heading(ui, "Parse health");
            muted(ui, format!("Parsed {} · Dropped {} · Span {}",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
                fmt_dur((snap.last_t - snap.first_t).max(0.0))));
            ui.add_space(8.0);
            heading(ui, "Recent segments");
            for (name, s, e, d, boss, _gap) in segments(snap, st.segment).iter().rev().take(6) {
                ui.horizontal(|ui| {
                    if *boss { ui.label(egui::RichText::new("🔥").size(12.0)); }
                    ui.label(egui::RichText::new(name).size(12.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} · {}", fmt_dur(e - s), fmt_short(*d)));
                    });
                });
            }
        });
    });
}

fn party_graph(ui: &mut egui::Ui, snap: &Snap) {
    let n = snap.players.iter().map(|p| p.timeline.len()).max().unwrap_or(0);
    if n == 0 { muted(ui, "No timeline yet".into()); return; }
    let mut buckets = vec![0.0f64; n];
    for p in &snap.players { for (i, v) in p.timeline.iter().enumerate() { buckets[i] += v / 5.0; } }
    let max = buckets.iter().cloned().fold(1.0, f64::max);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 150.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 8.0, egui::Color32::from_rgb(248, 248, 252));
    let step = rect.width() / n.max(1) as f32;
    let pts: Vec<egui::Pos2> = buckets.iter().enumerate().map(|(i, v)| {
        egui::pos2(rect.left() + step * i as f32,
                   rect.bottom() - 6.0 - (rect.height() - 16.0) * (*v / max) as f32)
    }).collect();
    for w in pts.windows(2) {
        painter.line_segment([w[0], w[1]], egui::Stroke::new(2.0_f32, ACCENT));
        let mut fill = egui::Rect::from_min_max(
            egui::pos2(w[0].x, w[0].y.min(w[1].y)), egui::pos2(w[1].x, rect.bottom() - 6.0));
        fill.set_width(step.max(1.0));
        painter.rect_filled(fill, 0.0, egui::Color32::from_rgba_unmultiplied(79, 70, 229, 36));
    }
    painter.text(egui::pos2(rect.left() + 6.0, rect.top() + 6.0), egui::Align2::LEFT_TOP,
        format!("peak {}", fmt_short(max)), egui::FontId::proportional(11.0), MUTED);
}

fn players(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            heading(ui, &format!("Party Overview ({})", snap.players.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.checkbox(&mut st.split_pets, "Split Pets");
            });
        });
        muted(ui, "Combat DPS = damage / total encounter time (labelled, one denominator everywhere). Click a player for full attack breakdown.".into());
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("players").striped(true).spacing([20.0, 14.0]).show(ui, |ui| {
                for h in ["#", "Player", "Class", "Damage", "DPS", "Combat DPS", "Hits", "Crit%", "CA%", "Deaths", "Duration"] {
                    ui.label(egui::RichText::new(h).size(11.0).strong().color(MUTED));
                }
                ui.end_row();
                for (i, p) in snap.players.iter().enumerate() {
                    let class = class_of(p);
                    let span = (p.last_t - p.first_t).max(1.0);
                    ui.label(format!("{}", i + 1));
                    ui.horizontal(|ui| {
                        st.class_icon(ui, class);
                        if ui.add(egui::Button::new(egui::RichText::new(&p.name).strong().color(ACCENT)).frame(false).min_size(egui::vec2(0.0, 44.0))).clicked() {
                            st.selected_player = Some(p.name.clone());
                        }
                    });
                    ui.label(class);
                    ui.label(fmt_short(p.damage));
                    ui.label(fmt_short(p.damage / span));
                    ui.label(egui::RichText::new(fmt_short(snap.combat_dps(p.damage))).size(14.0).strong());
                    ui.label(fmt_full(p.hits as f64));
                    ui.label(format!("{:.1}%", p.crit_rate() * 100.0));
                    ui.label(format!("{:.1}%", p.ca_rate() * 100.0));
                    ui.label(format!("{}", p.deaths));
                    ui.label(fmt_dur(p.last_t - p.first_t));
                    ui.end_row();
                }
                if st.split_pets {
                    for ((owner, pet), s) in &snap.pets {
                        ui.label("🐾");
                        ui.label(format!("{pet} ({owner})"));
                        ui.label("Pet");
                        ui.label(fmt_short(s.damage));
                        ui.label("—"); ui.label("—");
                        ui.label(fmt_full(s.hits as f64));
                        ui.label(format!("{:.1}%", if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }));
                        ui.label(format!("{:.1}%", if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 }));
                        ui.label("—");
                        ui.label(fmt_dur(s.last_t - s.first_t));
                        ui.end_row();
                    }
                }
            });
        });
    });
}

fn player_detail(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap, p: &PlayerStats) {
    let class = class_of(p);
    ui.horizontal(|ui| {
        if ui.button("← Players").clicked() { st.selected_player = None; }
        st.class_icon(ui, class);
        ui.label(egui::RichText::new(&p.name).size(20.0).strong());
        ui.label(egui::RichText::new(class).size(12.0).color(ACCENT).strong());
        if !p.handle.is_empty() { muted(ui, format!("@{}", p.handle)); }
    });
    ui.add_space(8.0);
    ui.columns(5, |cols| {
        for (i, (label, value)) in [
            ("Damage", fmt_short(p.damage)),
            ("Combat DPS", fmt_short(snap.combat_dps(p.damage))),
            ("Hits", fmt_full(p.hits as f64)),
            ("Crit / CA", format!("{:.1}% / {:.1}%", p.crit_rate() * 100.0, p.ca_rate() * 100.0)),
            ("Deaths", format!("{}", p.deaths)),
        ].iter().enumerate() {
            card(&mut cols[i], |ui| {
                muted(ui, label.to_string());
                ui.label(egui::RichText::new(value).size(20.0).strong());
            });
        }
    });
    ui.add_space(16.0);
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Damage Out — full attack breakdown with icons
        card(ui, |ui| {
            heading(ui, "Damage Out — attack breakdown");
            ui.add_space(6.0);
            let mut powers: Vec<_> = p.power_stats.iter().collect();
            powers.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
            egui::Grid::new("powers").striped(true).spacing([18.0, 12.0]).show(ui, |ui| {
                for h in ["Power", "Category", "Hits", "Damage", "%", "Avg", "Max", "Crit%", "CA%", "Base", "Mult"] {
                    ui.label(egui::RichText::new(h).size(11.0).strong().color(MUTED));
                }
                ui.end_row();
                for (name, s) in &powers {
                    ui.horizontal(|ui| {
                        st.power_icon(ui, name);
                        ui.label(egui::RichText::new(if s.pet() { format!("{name} 🐾") } else { name.to_string() }).size(12.0));
                    });
                    ui.label(powerdb::category(name, s.pet()));
                    ui.label(fmt_full(s.hits as f64));
                    ui.label(egui::RichText::new(fmt_short(s.damage)).strong());
                    ui.label(format!("{:.1}%", if p.damage > 0.0 { s.damage / p.damage * 100.0 } else { 0.0 }));
                    ui.label(fmt_short(if s.hits > 0 { s.damage / s.hits as f64 } else { 0.0 }));
                    ui.label(fmt_short(s.max));
                    ui.label(format!("{:.1}%", if s.hits > 0 { s.crits as f64 / s.hits as f64 * 100.0 } else { 0.0 }));
                    ui.label(format!("{:.1}%", if s.hits > 0 { s.flanks as f64 / s.hits as f64 * 100.0 } else { 0.0 }));
                    ui.label(fmt_short(s.base));
                    ui.label(format!("{:.2}×", if s.base > 0.0 { s.damage / s.base } else { 0.0 }));
                    ui.end_row();
                }
            });
            muted(ui, format!("Total {} hits · {} damage · {:.1}% crit · {:.1}% CA · max hit {} ({})",
                fmt_full(p.hits as f64), fmt_short(p.damage), p.crit_rate() * 100.0,
                p.ca_rate() * 100.0, fmt_short(p.max_hit), p.max_hit_power));
        });
        ui.add_space(16.0);
        ui.columns(2, |cols| {
            card(&mut cols[0], |ui| {
                heading(ui, "Healing");
                amount_table(ui, st, &p.healing_powers, p.healing);
                ui.add_space(8.0);
                heading(ui, "Shielding");
                amount_table(ui, st, &p.shielding_powers, p.shielded);
            });
            card(&mut cols[1], |ui| {
                heading(ui, "Damage Taken (by source)");
                let mut taken: Vec<_> = p.taken_by_source.iter().collect();
                taken.sort_by(|a, b| b.1.damage.partial_cmp(&a.1.damage).unwrap());
                for ((src, power), s) in taken.iter().take(15) {
                    ui.horizontal(|ui| {
                        st.power_icon(ui, power);
                        ui.label(egui::RichText::new(format!("{src} — {power}")).size(12.0));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            muted(ui, format!("{} hits · max {}", s.hits, fmt_short(s.max)));
                            ui.label(fmt_short(s.damage));
                        });
                    });
                }
                ui.add_space(8.0);
                heading(ui, &format!("Deaths ({})", p.deaths));
                for (t, killer) in p.death_log.iter().rev().take(10) {
                    muted(ui, format!("{} — killed by {}", fmt_dur(t - snap.first_t), killer));
                }
            });
        });
        ui.add_space(16.0);
        card(ui, |ui| {
            heading(ui, "Timeline — latest activations");
            let mut acts: Vec<_> = p.activations.iter().collect();
            acts.sort_by(|a, b| b.t.partial_cmp(&a.t).unwrap());
            for a in acts.iter().take(60) {
                ui.horizontal(|ui| {
                    muted(ui, fmt_dur(a.t - snap.first_t));
                    st.power_icon(ui, &a.power);
                    ui.label(egui::RichText::new(&a.power).size(12.0));
                    muted(ui, a.category.to_string());
                    if a.crit { ui.label(egui::RichText::new("CRIT").size(10.0).strong().color(GOLD)); }
                    if a.flank { ui.label(egui::RichText::new("CA").size(10.0).strong().color(CA_BLUE)); }
                    if a.deflected { ui.label(egui::RichText::new("DEFL").size(10.0).color(MUTED)); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{:.2}×", if a.base > 0.0 { a.damage / a.base } else { 0.0 }));
                        ui.label(fmt_short(a.damage));
                    });
                });
            }
            if acts.is_empty() { muted(ui, "No categorized activations yet".into()); }
        });
    });
}

fn amount_table(ui: &mut egui::Ui, st: &mut DashState,
                map: &HashMap<String, nw_core::AmountStats>, total: f64) {
    let mut rows: Vec<_> = map.iter().collect();
    rows.sort_by(|a, b| b.1.amount.partial_cmp(&a.1.amount).unwrap());
    if rows.is_empty() { muted(ui, "None".into()); return; }
    for (name, s) in rows.iter().take(12) {
        ui.horizontal(|ui| {
            st.power_icon(ui, name);
            ui.label(egui::RichText::new(name.as_str()).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                muted(ui, format!("{:.1}% · {} hits", if total > 0.0 { s.amount / total * 100.0 } else { 0.0 }, s.hits));
                ui.label(fmt_short(s.amount));
            });
        });
    }
}

fn encounters(ui: &mut egui::Ui, st: &mut DashState, snap: &Snap) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            heading(ui, "Encounters");
            ui.label(egui::RichText::new("Segment by").size(12.0).color(MUTED));
            for mode in [SegmentMode::Encounter, SegmentMode::Boss, SegmentMode::Min1,
                         SegmentMode::Min5, SegmentMode::Min15, SegmentMode::Session] {
                let sel = st.segment == mode;
                let btn = egui::Button::new(egui::RichText::new(mode.label()).size(11.0)
                    .color(if sel { egui::Color32::WHITE } else { INK }))
                    .fill(if sel { INK } else { SURFACE }).corner_radius(255)
                    .stroke(egui::Stroke::new(1.0_f32, BORDER));
                if ui.add(btn).clicked() { st.segment = mode; }
            }
        });
        let segs = segments(snap, st.segment);
        muted(ui, format!("{} segments · combat {} · leave /combatlog 1 on all day, segments stay bounded in RAM",
            segs.len(), fmt_dur(snap.combat_time())));
        ui.add_space(8.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            for (name, s, e, d, boss, gap) in segs.iter().rev() {
                ui.horizontal(|ui| {
                    if *boss { ui.label("🔥"); }
                    ui.label(egui::RichText::new(name).size(13.0).strong());
                    if *gap > 5.0 { muted(ui, format!("idle {} before", fmt_dur(*gap))); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        muted(ui, format!("{} DPS", fmt_short(if e > s { d / (e - s) } else { 0.0 })));
                        ui.label(egui::RichText::new(fmt_short(*d)).strong());
                        muted(ui, fmt_dur(e - s));
                    });
                });
                ui.separator();
            }
            if segs.is_empty() { muted(ui, "No encounters yet — fight something.".into()); }
        });
    });
}

fn diagnostics(ui: &mut egui::Ui, snap: &Snap) {
    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            heading(ui, "Parse stats");
            muted(ui, format!("Parsed {} · Dropped {} · Players {} · Encounters {}",
                fmt_full(snap.parsed as f64), fmt_full(snap.dropped as f64),
                snap.players.len(), snap.encounters.len()));
            ui.add_space(8.0);
            heading(ui, "Record types");
            for (k, v) in &snap.types { ui.horizontal(|ui| {
                ui.label(k); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                    |ui| { ui.label(fmt_full(*v as f64)); }); }); }
            ui.add_space(8.0);
            heading(ui, "Flags");
            for (k, v) in &snap.flags { ui.horizontal(|ui| {
                ui.label(k); ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),
                    |ui| { ui.label(fmt_full(*v as f64)); }); }); }
        });
        card(&mut cols[1], |ui| {
            heading(ui, "Dropped line samples");
            if snap.dropped_samples.is_empty() { muted(ui, "None dropped 🎉".into()); }
            for s in &snap.dropped_samples {
                ui.label(egui::RichText::new(s).size(10.0).color(MUTED).monospace());
            }
            ui.add_space(8.0);
            heading(ui, "About");
            muted(ui, "DPSPULSE native Rust dashboard. Icons: Official Neverwinter Wiki game art (Cryptic/Gearbox), unofficial fan tool. Browser dashboard remains optional secondary (Open Web Sync).".into());
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fmt_and_norm() {
        assert_eq!(fmt_short(5_084_690_794.0), "5.1B");
        assert_eq!(fmt_full(13548.0), "13,548");
        assert_eq!(norm("Split the Sky"), "splitthesky");
        assert_eq!(fmt_dur(4061.0), "67m 41s");
    }
    #[test]
    fn combat_dps_dummy_fallback_not_zero() {
        // Screenshot: 26.6M damage, 83s span, dummy encounter excluded -> was 0.
        let mut p = PlayerStats::default();
        p.name = "DummyTester".into(); p.damage = 26_600_000.0; p.first_t = 0.0; p.last_t = 83.0;
        let snap = Snap { players: vec![p], encounters: vec![], parsed: 0, dropped: 0,
            types: vec![], flags: vec![], dropped_samples: vec![], pets: vec![], first_t: 0.0, last_t: 83.0 };
        assert!((snap.combat_dps(26_600_000.0) - 320_481.0).abs() < 1000.0);
    }
    #[test]
    fn icon_pack_decodes() {
        let png = crate::icons::icon_png("classes-ranger").expect("ranger icon");
        assert!(decode_png(png).is_some());
        assert!(crate::icons::INDEX.len() >= 128);
    }
}
