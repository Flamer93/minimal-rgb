use crate::color::Rgb;
use crate::model::{HeaderConfig, HeaderInfo, HeaderKind};

/// Stable layout identifier used for the synced GPU on the 2D canvas.
pub const GPU_LAYOUT_ID: &str = "gpu";
pub const DEFAULT_LAYOUT_SCALE: f32 = 1.0;
pub const MIN_LAYOUT_SCALE: f32 = 0.40;
pub const MAX_LAYOUT_SCALE: f32 = 3.00;
pub const MIN_LAYOUT_FAN_COUNT: u8 = 1;
pub const MAX_LAYOUT_FAN_COUNT: u8 = 8;

/// Visual & physical device shape on the 2D PC-case layout canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LayoutItemKind {
    #[default]
    Fan,
    Aio,
    Strip,
    Ram,
    Gpu,
}

impl LayoutItemKind {
    pub const ALL: [Self; 5] = [Self::Fan, Self::Aio, Self::Strip, Self::Ram, Self::Gpu];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fan => "fan",
            Self::Aio => "aio",
            Self::Strip => "strip",
            Self::Ram => "ram",
            Self::Gpu => "gpu",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Fan => "Fan",
            Self::Aio => "AIO",
            Self::Strip => "Strip",
            Self::Ram => "RAM",
            Self::Gpu => "GPU",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "fan" | "fans" => Some(Self::Fan),
            "aio" | "pump" | "cooler" | "radiator" | "waterblock" => Some(Self::Aio),
            "strip" | "led_strip" | "bar" => Some(Self::Strip),
            "ram" | "dimm" | "memory" => Some(Self::Ram),
            "gpu" | "graphics" | "vga" => Some(Self::Gpu),
            _ => None,
        }
    }

    pub const fn supports_fan_count(self) -> bool {
        matches!(self, Self::Fan | Self::Aio)
    }

    /// Physical length of a single unit in normalized canvas coordinates when sampling
    /// multi-LED strips or multi-zone devices along their placed orientation axis.
    pub const fn default_span(self) -> f32 {
        match self {
            Self::Fan => 0.16,
            Self::Aio => 0.17,
            Self::Strip => 0.34,
            Self::Ram => 0.16,
            Self::Gpu => 0.30,
        }
    }
}

/// Direction along which spatial waves, sweeps, and transitions travel across the PC case.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SweepDirection {
    #[default]
    LeftToRight,
    RightToLeft,
    TopToBottom,
    BottomToTop,
    Radial,
}

impl SweepDirection {
    pub const ALL: [Self; 5] = [
        Self::LeftToRight,
        Self::RightToLeft,
        Self::TopToBottom,
        Self::BottomToTop,
        Self::Radial,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LeftToRight => "left_to_right",
            Self::RightToLeft => "right_to_left",
            Self::TopToBottom => "top_to_bottom",
            Self::BottomToTop => "bottom_to_top",
            Self::Radial => "radial",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::LeftToRight => "Left -> Right",
            Self::RightToLeft => "Right -> Left",
            Self::TopToBottom => "Top -> Bottom",
            Self::BottomToTop => "Bottom -> Top",
            Self::Radial => "Radial Out",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "left_to_right" | "ltr" | "right" => Some(Self::LeftToRight),
            "right_to_left" | "rtl" | "left" => Some(Self::RightToLeft),
            "top_to_bottom" | "ttb" | "down" => Some(Self::TopToBottom),
            "bottom_to_top" | "btt" | "up" => Some(Self::BottomToTop),
            "radial" | "radial_out" | "outward" => Some(Self::Radial),
            _ => None,
        }
    }
}

/// Quantize a normalized canvas coordinate into `[0.0, 1.0]` at 0.001 precision so TOML
/// serialization and deserialization round-trip cleanly.
pub fn quantize_coord(v: f32) -> f32 {
    if !v.is_finite() {
        return 0.5;
    }
    (v.clamp(0.0, 1.0) * 1000.0).round() / 1000.0
}

/// Quantize a device visual/spatial scale factor into `[MIN_LAYOUT_SCALE, MAX_LAYOUT_SCALE]`
/// at 0.01 precision so TOML serialization and deserialization round-trip cleanly.
pub fn quantize_scale(v: f32) -> f32 {
    if !v.is_finite() {
        return DEFAULT_LAYOUT_SCALE;
    }
    (v.clamp(MIN_LAYOUT_SCALE, MAX_LAYOUT_SCALE) * 100.0).round() / 100.0
}

/// Clamp fan count on a Fan or AIO layout item into `[MIN_LAYOUT_FAN_COUNT, MAX_LAYOUT_FAN_COUNT]`.
pub const fn clamp_fan_count(n: u8) -> u8 {
    if n < MIN_LAYOUT_FAN_COUNT {
        MIN_LAYOUT_FAN_COUNT
    } else if n > MAX_LAYOUT_FAN_COUNT {
        MAX_LAYOUT_FAN_COUNT
    } else {
        n
    }
}

/// Normalize any degree angle to one of `0`, `90`, `180`, `270`.
pub const fn normalize_rotation(deg: u16) -> u16 {
    let snapped = ((deg as u32 + 45) / 90) % 4;
    (snapped * 90) as u16
}

/// Result of [`LayoutConfig::remove_one_fan`] — always scoped to one selected layout item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoveOneFan {
    /// Daisy-chain count on the selected Fan/AIO dropped by one.
    Decremented { remaining: u8 },
    /// The selected user-added hub fan item was deleted from the canvas.
    RemovedHubItem,
}

/// A single positioned hardware target (motherboard header or synced GPU) on the 2D layout canvas.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutItem {
    /// Matches `HeaderInfo::id` (e.g. `"d_led1"`, `"led_c1"`) or `GPU_LAYOUT_ID` (`"gpu"`).
    pub id: String,
    /// Normalized horizontal center `[0.0, 1.0]` (0.0 = left/rear, 1.0 = right/front).
    pub x: f32,
    /// Normalized vertical center `[0.0, 1.0]` (0.0 = top, 1.0 = bottom).
    pub y: f32,
    pub kind: LayoutItemKind,
    /// Orientation in degrees (`0`, `90`, `180`, `270`).
    /// `0` = points right (+X), `90` = down (+Y), `180` = left (-X), `270` = up (-Y).
    pub rotation_deg: u16,
    /// Flips the physical LED traversal direction along the item's axis.
    pub reversed: bool,
    /// Visual and physical horizontal width/length multiplier (`0.40..=3.00`, default `1.0`).
    pub scale_x: f32,
    /// Visual and physical vertical height multiplier (`0.40..=3.00`, default `1.0`).
    pub scale_y: f32,
    /// Number of fans daisy-chained on this item (used by `Fan` and `Aio`, `1..=8`).
    pub fan_count: u8,
    /// Optional physical header ID when this item is an extra user-added fan/group plugged into
    /// a fan hub or splitter (`None` for primary motherboard headers & `"gpu"`).
    pub header_id: Option<String>,
}

impl LayoutItem {
    pub fn new(
        id: impl Into<String>,
        x: f32,
        y: f32,
        kind: LayoutItemKind,
        rotation_deg: u16,
        reversed: bool,
    ) -> Self {
        Self {
            id: id.into(),
            x: quantize_coord(x),
            y: quantize_coord(y),
            kind,
            rotation_deg: normalize_rotation(rotation_deg),
            reversed,
            scale_x: DEFAULT_LAYOUT_SCALE,
            scale_y: DEFAULT_LAYOUT_SCALE,
            fan_count: MIN_LAYOUT_FAN_COUNT,
            header_id: None,
        }
    }

    pub fn with_header_id(mut self, header_id: impl Into<String>) -> Self {
        let h = header_id.into();
        self.header_id = if h.is_empty() { None } else { Some(h) };
        self
    }

    /// Physical header ID driving this item (either its linked hub parent or its own `id`).
    pub fn source_header_id(&self) -> &str {
        self.header_id.as_deref().unwrap_or(&self.id)
    }

    /// Returns `true` when this item is an extra user-added hub fan/device on the canvas.
    pub fn is_hub_fan(&self) -> bool {
        self.header_id.is_some()
    }

    pub fn with_scale(mut self, scale: f32) -> Self {
        let q = quantize_scale(scale);
        self.scale_x = q;
        self.scale_y = q;
        self
    }

    pub fn with_size(mut self, scale_x: f32, scale_y: f32) -> Self {
        self.scale_x = quantize_scale(scale_x);
        self.scale_y = quantize_scale(scale_y);
        self
    }

    pub fn with_fan_count(mut self, count: u8) -> Self {
        self.fan_count = clamp_fan_count(count);
        self
    }

    pub fn set_position(&mut self, x: f32, y: f32) {
        self.x = quantize_coord(x);
        self.y = quantize_coord(y);
    }

    pub fn set_scale_x(&mut self, scale_x: f32) {
        self.scale_x = quantize_scale(scale_x);
    }

    pub fn set_scale_y(&mut self, scale_y: f32) {
        self.scale_y = quantize_scale(scale_y);
    }

    pub fn adjust_scale_x(&mut self, delta: f32) {
        self.scale_x = quantize_scale(self.scale_x + delta);
    }

    pub fn adjust_scale_y(&mut self, delta: f32) {
        self.scale_y = quantize_scale(self.scale_y + delta);
    }

    pub fn set_fan_count(&mut self, count: u8) {
        self.fan_count = clamp_fan_count(count);
    }

    pub fn effective_fan_count(&self) -> u8 {
        if self.kind.supports_fan_count() {
            clamp_fan_count(self.fan_count)
        } else {
            1
        }
    }

    /// Physical scale factor along the item's primary LED axis (`scale_y` when vertical, `scale_x` when horizontal).
    pub fn axis_scale(&self) -> f32 {
        if self.is_vertical() {
            quantize_scale(self.scale_y)
        } else {
            quantize_scale(self.scale_x)
        }
    }

    /// Physical scale factor perpendicular to the item's primary LED axis.
    pub fn cross_scale(&self) -> f32 {
        if self.is_vertical() {
            quantize_scale(self.scale_x)
        } else {
            quantize_scale(self.scale_y)
        }
    }

    pub fn effective_span(&self) -> f32 {
        let base = match self.kind {
            LayoutItemKind::Fan => {
                (0.16 + 0.13 * (self.effective_fan_count().saturating_sub(1) as f32)).min(0.92)
            }
            LayoutItemKind::Aio => {
                (0.17 + 0.13 * (self.effective_fan_count().saturating_sub(1) as f32)).min(0.92)
            }
            LayoutItemKind::Strip => LayoutItemKind::Strip.default_span(),
            LayoutItemKind::Ram => LayoutItemKind::Ram.default_span(),
            LayoutItemKind::Gpu => LayoutItemKind::Gpu.default_span(),
        };
        (base * self.axis_scale()).clamp(0.06, 0.98)
    }

    pub fn rotate_90_cw(&mut self) {
        self.rotation_deg = normalize_rotation(self.rotation_deg.wrapping_add(90));
    }

    pub fn effective_axis(&self) -> (f32, f32) {
        item_axis_vector(self.rotation_deg, self.reversed)
    }

    pub fn is_vertical(&self) -> bool {
        let r = normalize_rotation(self.rotation_deg);
        r == 90 || r == 270
    }
}

/// Complete 2D spatial layout configuration persisted in `config.toml`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutConfig {
    pub sweep_direction: SweepDirection,
    pub items: Vec<LayoutItem>,
}

impl LayoutConfig {
    pub fn item(&self, id: &str) -> Option<&LayoutItem> {
        self.items.iter().find(|it| it.id == id)
    }

    pub fn item_mut(&mut self, id: &str) -> Option<&mut LayoutItem> {
        self.items.iter_mut().find(|it| it.id == id)
    }

    pub fn upsert_item(&mut self, item: LayoutItem) {
        if let Some(existing) = self.item_mut(&item.id) {
            *existing = item;
        } else {
            self.items.push(item);
        }
    }

    /// Return all placed items driven by physical header `header_id` (primary item first, then
    /// any user-added fan hub entries linked to that header).
    pub fn items_for_header<'a>(&'a self, header_id: &str) -> Vec<&'a LayoutItem> {
        let mut out = Vec::new();
        if let Some(primary) = self.items.iter().find(|it| it.id == header_id) {
            out.push(primary);
        }
        for it in &self.items {
            if it.header_id.as_deref() == Some(header_id) && it.id != header_id {
                out.push(it);
            }
        }
        out
    }

    /// Add an extra fan/group on the 2D PC case canvas linked to a physical motherboard header
    /// (for users running a 1-to-N ARGB fan hub or splitter plugged into one header).
    pub fn add_hub_fan(&mut self, parent_header_id: &str) -> String {
        let mut n: usize = 1;
        let new_id = loop {
            let cand = format!("hub_{}_{}", parent_header_id, n);
            if self.item(&cand).is_none() {
                break cand;
            }
            n += 1;
        };

        // Pick a sensible non-overlapping spot inside the mid-tower case
        const CANDIDATES: [(f32, f32, u16); 6] = [
            (0.86, 0.44, 90), // Front intake
            (0.14, 0.28, 90), // Rear exhaust
            (0.50, 0.14, 0),  // Top exhaust
            (0.50, 0.86, 0),  // Bottom intake
            (0.86, 0.22, 90), // Front-upper
            (0.86, 0.68, 90), // Front-lower
        ];
        let mut best = CANDIDATES[0];
        let mut best_min_dist2 = -1.0_f32;
        for cand in CANDIDATES {
            let min_d2 = self
                .items
                .iter()
                .map(|it| {
                    let dx = it.x - cand.0;
                    let dy = it.y - cand.1;
                    dx * dx + dy * dy
                })
                .fold(f32::INFINITY, f32::min);
            if min_d2 > best_min_dist2 {
                best_min_dist2 = min_d2;
                best = cand;
            }
        }

        let item = LayoutItem::new(
            new_id.clone(),
            best.0,
            best.1,
            LayoutItemKind::Fan,
            best.2,
            false,
        )
        .with_header_id(parent_header_id);
        self.items.push(item);
        new_id
    }

    /// Remove a user-added hub fan item (never removes real hardware headers or the GPU).
    pub fn remove_hub_fan(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|it| !(it.id == id && it.is_hub_fan()));
        self.items.len() != before
    }

    /// Whether the Position "Remove Fan" control should offer to act on `id`.
    ///
    /// True for a daisy-chain with more than one fan, or for a user-added hub fan item.
    pub fn can_remove_one_fan(&self, id: &str) -> bool {
        let Some(item) = self.item(id) else {
            return false;
        };
        if item.is_hub_fan() {
            return true;
        }
        item.kind.supports_fan_count() && item.effective_fan_count() > MIN_LAYOUT_FAN_COUNT
    }

    /// Remove one fan from the selected layout item only.
    ///
    /// - Fan/AIO with `fan_count > 1`: decrement count (other canvas items unchanged).
    /// - Hub fan at count 1: delete that hub item (parent header / siblings stay).
    /// - Never deletes a primary motherboard header or the GPU.
    pub fn remove_one_fan(&mut self, id: &str) -> Option<RemoveOneFan> {
        let (is_hub, count, supports) = {
            let item = self.item(id)?;
            (
                item.is_hub_fan(),
                item.effective_fan_count(),
                item.kind.supports_fan_count(),
            )
        };
        if supports && count > MIN_LAYOUT_FAN_COUNT {
            let item = self.item_mut(id)?;
            item.set_fan_count(count - 1);
            return Some(RemoveOneFan::Decremented {
                remaining: item.effective_fan_count(),
            });
        }
        if is_hub && self.remove_hub_fan(id) {
            return Some(RemoveOneFan::RemovedHubItem);
        }
        None
    }

    /// Ensure every detected motherboard header and (when `include_gpu`) the GPU entry have
    /// sensible PC-case default positions without overwriting any existing user placement.
    pub fn ensure_defaults(
        &mut self,
        headers: &[HeaderInfo],
        include_gpu: bool,
        header_configs: &[HeaderConfig],
    ) {
        for (idx, h) in headers.iter().enumerate() {
            if self.item(&h.id).is_none() {
                let custom_name = header_configs
                    .iter()
                    .find(|c| c.id == h.id)
                    .and_then(|c| c.custom_name.as_deref());
                self.items
                    .push(default_item_for_header(h, custom_name, idx));
            }
        }
        if include_gpu && self.item(GPU_LAYOUT_ID).is_none() {
            self.items.push(default_gpu_item());
        }
    }

    /// Reset all positions, shapes, rotations, and flips back to PC-case defaults.
    pub fn reset_defaults(
        &mut self,
        headers: &[HeaderInfo],
        include_gpu: bool,
        header_configs: &[HeaderConfig],
    ) {
        self.items.clear();
        self.ensure_defaults(headers, include_gpu, header_configs);
    }
}

pub fn default_gpu_item() -> LayoutItem {
    LayoutItem::new(GPU_LAYOUT_ID, 0.48, 0.64, LayoutItemKind::Gpu, 0, false)
}

/// Infer a sensible PC-case default position and shape for a motherboard header using its
/// user-assigned name (when present), kind, and slot index.
pub fn default_item_for_header(
    header: &HeaderInfo,
    custom_name: Option<&str>,
    slot_index: usize,
) -> LayoutItem {
    let hint = custom_name
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| header.name.to_ascii_lowercase());

    let inferred_kind = if hint.contains("ram") || hint.contains("mem") || hint.contains("dimm") {
        LayoutItemKind::Ram
    } else if hint.contains("gpu") || hint.contains("vga") {
        LayoutItemKind::Gpu
    } else if hint.contains("aio")
        || hint.contains("pump")
        || hint.contains("cooler")
        || hint.contains("water")
        || hint.contains("rad")
    {
        LayoutItemKind::Aio
    } else if hint.contains("strip") || hint.contains("bar") || header.kind == HeaderKind::Rgb12V {
        LayoutItemKind::Strip
    } else {
        LayoutItemKind::Fan
    };

    if hint.contains("top") {
        return LayoutItem::new(&header.id, 0.50, 0.14, inferred_kind, 0, false);
    }
    if hint.contains("bottom") || hint.contains("bot") {
        return LayoutItem::new(&header.id, 0.50, 0.86, inferred_kind, 0, false);
    }
    if hint.contains("front") || hint.contains("intake") {
        return LayoutItem::new(&header.id, 0.85, 0.50, inferred_kind, 90, false);
    }
    if hint.contains("rear") || hint.contains("back") || hint.contains("exhaust") {
        return LayoutItem::new(&header.id, 0.15, 0.34, inferred_kind, 90, false);
    }
    if inferred_kind == LayoutItemKind::Aio || hint.contains("cpu") {
        return LayoutItem::new(&header.id, 0.44, 0.38, inferred_kind, 0, false);
    }
    if inferred_kind == LayoutItemKind::Ram {
        return LayoutItem::new(&header.id, 0.60, 0.36, LayoutItemKind::Ram, 90, false);
    }

    // Standard PC-case fallback layout by slot index.
    match slot_index {
        0 => LayoutItem::new(&header.id, 0.50, 0.15, inferred_kind, 0, false),
        1 => LayoutItem::new(&header.id, 0.84, 0.48, inferred_kind, 90, false),
        2 => LayoutItem::new(&header.id, 0.50, 0.85, inferred_kind, 0, false),
        3 => LayoutItem::new(&header.id, 0.16, 0.42, inferred_kind, 90, false),
        n => {
            let x = 0.25 + ((n % 4) as f32) * 0.16;
            let y = 0.38 + (((n / 4) % 3) as f32) * 0.18;
            LayoutItem::new(&header.id, x, y, inferred_kind, 0, false)
        }
    }
}

/// Unit axis vector `(dx, dy)` along which LED indices `0..led_count` advance on the canvas.
pub fn item_axis_vector(rotation_deg: u16, reversed: bool) -> (f32, f32) {
    let (dx, dy) = match normalize_rotation(rotation_deg) {
        0 => (1.0, 0.0),
        90 => (0.0, 1.0),
        180 => (-1.0, 0.0),
        _ => (0.0, -1.0),
    };
    if reversed {
        (-dx, -dy)
    } else {
        (dx, dy)
    }
}

/// Compute the normalized 2D canvas center `(x, y)` in `[0.0, 1.0]^2` for fan slot `fan_index`
/// out of `item.effective_fan_count()` on a `Fan` or `Aio` layout item.
pub fn sample_fan_center_position(item: &LayoutItem, fan_index: usize) -> (f32, f32) {
    let cx = item.x.clamp(0.0, 1.0);
    let cy = item.y.clamp(0.0, 1.0);
    let fans = item.effective_fan_count() as usize;
    if fans <= 1 {
        return (cx, cy);
    }
    let idx = fan_index.min(fans - 1);
    let span = item.effective_span();
    let u = ((idx as f32 + 0.5) / fans as f32) - 0.5;
    let (dx, dy) = item.effective_axis();
    (
        (cx + dx * u * span).clamp(0.0, 1.0),
        (cy + dy * u * span).clamp(0.0, 1.0),
    )
}

/// Compute the normalized sweep coordinate `t` in `[0.0, 1.0]` for one fan slot on a `Fan`/`Aio`.
pub fn sample_fan_center_t(
    item: &LayoutItem,
    fan_index: usize,
    direction: SweepDirection,
) -> f32 {
    let (fx, fy) = sample_fan_center_position(item, fan_index);
    spatial_coordinate(fx, fy, direction)
}

/// Compute the normalized 2D canvas position `(x, y)` in `[0.0, 1.0]^2` for LED `led_index`
/// out of `led_count` on `item`. Single-LED/zone items (`led_count <= 1`) return the item center.
pub fn sample_led_position(item: &LayoutItem, led_index: usize, led_count: usize) -> (f32, f32) {
    let cx = item.x.clamp(0.0, 1.0);
    let cy = item.y.clamp(0.0, 1.0);
    if led_count <= 1 {
        return (cx, cy);
    }
    let idx = led_index.min(led_count - 1);
    let span = item.effective_span();
    let (dx, dy) = item.effective_axis();

    if item.kind.supports_fan_count() {
        let fans = item.effective_fan_count() as usize;
        let fan_idx = ((idx * fans) / led_count).min(fans - 1);
        let start = (fan_idx * led_count) / fans;
        let end = (((fan_idx + 1) * led_count) / fans).max(start + 1);
        let fan_leds = end - start;
        let local_idx = idx.saturating_sub(start);
        let (fx, fy) = sample_fan_center_position(item, fan_idx);
        if fan_leds <= 1 {
            return (fx, fy);
        }
        let radius_axis = (span / fans as f32) * 0.38;
        let radius_cross = (item.kind.default_span() * item.cross_scale() * 0.38).clamp(0.02, 0.45);
        let perp_x = -dy;
        let perp_y = dx;
        let theta = (local_idx as f32 / fan_leds as f32) * core::f32::consts::TAU;
        let lx = fx - dx * radius_axis * theta.cos() + perp_x * radius_cross * theta.sin();
        let ly = fy - dy * radius_axis * theta.cos() + perp_y * radius_cross * theta.sin();
        return (lx.clamp(0.0, 1.0), ly.clamp(0.0, 1.0));
    }

    let u = (idx as f32 / (led_count - 1) as f32) - 0.5;
    (
        (cx + dx * u * span).clamp(0.0, 1.0),
        (cy + dy * u * span).clamp(0.0, 1.0),
    )
}

/// Project a normalized 2D canvas coordinate `(x, y)` onto a normalized sweep axis `t` in `[0.0, 1.0]`.
pub fn spatial_coordinate(x: f32, y: f32, direction: SweepDirection) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let y = y.clamp(0.0, 1.0);
    match direction {
        SweepDirection::LeftToRight => x,
        SweepDirection::RightToLeft => 1.0 - x,
        SweepDirection::TopToBottom => y,
        SweepDirection::BottomToTop => 1.0 - y,
        SweepDirection::Radial => {
            let dx = x - 0.5;
            let dy = y - 0.5;
            // Max distance from center (0.5, 0.5) to any corner is sqrt(0.5) ~= 0.70710678.
            let dist = (dx * dx + dy * dy).sqrt();
            (dist / core::f32::consts::FRAC_1_SQRT_2).clamp(0.0, 1.0)
        }
    }
}

/// Compute the normalized sweep coordinate `t` in `[0.0, 1.0]` for one LED on a placed item.
pub fn sample_item_led_t(
    item: &LayoutItem,
    led_index: usize,
    led_count: usize,
    direction: SweepDirection,
) -> f32 {
    let (lx, ly) = sample_led_position(item, led_index, led_count);
    spatial_coordinate(lx, ly, direction)
}

/// Compute the normalized sweep coordinate `t` in `[0.0, 1.0]` for a single-zone item's center.
pub fn sample_item_center_t(item: &LayoutItem, direction: SweepDirection) -> f32 {
    spatial_coordinate(item.x, item.y, direction)
}

/// Sample a continuous traveling wave at spatial coordinate `spatial_t` in `[0.0, 1.0]` and
/// temporal wave phase `time_phase` in `[0.0, 1.0)`.
///
/// As `time_phase` advances `0 -> 1`, crests travel strictly from `spatial_t = 0` toward
/// `spatial_t = 1` (the physical `SweepDirection`).
pub fn sample_spatial_wave_color(palette: &[Rgb], spatial_t: f32, time_phase: f32) -> Rgb {
    let phase = (time_phase - spatial_t).rem_euclid(1.0);
    match palette.len() {
        0 => Rgb::WHITE,
        1 => {
            // Single-color spatial wave: travel a smooth brightness crest while preserving exact hue.
            let crest = 0.5 * (1.0 + (phase * core::f32::consts::TAU).cos());
            let factor = 0.22 + 0.78 * crest;
            let c = palette[0];
            Rgb::new(
                (f32::from(c.r) * factor).round().clamp(0.0, 255.0) as u8,
                (f32::from(c.g) * factor).round().clamp(0.0, 255.0) as u8,
                (f32::from(c.b) * factor).round().clamp(0.0, 255.0) as u8,
            )
        }
        _ => Rgb::sample_palette_fan(palette, phase),
    }
}

/// Sample a crisp directional sweep/wipe at spatial coordinate `spatial_t` in `[0.0, 1.0]`.
///
/// - With 2+ colors: performs a smooth directional color wipe where each palette color sweeps
///   cleanly across the previous color from `spatial_t = 0.0` to `1.0`.
/// - With 1 color: sweeps a bright traveling scanner beam from `spatial_t = 0.0` to `1.0`
///   over a subtle 15% ambient glow so direction is unmistakably visible.
pub fn sample_spatial_sweep_color(palette: &[Rgb], spatial_t: f32, elapsed_cycles: f32) -> Rgb {
    let t = spatial_t.clamp(0.0, 1.0);
    let cyc = elapsed_cycles.max(0.0);
    match palette.len() {
        0 => Rgb::WHITE,
        1 => {
            // Beam center travels from -0.18 to 1.18 so it enters and exits the case cleanly.
            let u = cyc.fract();
            let head = -0.18 + u * 1.36;
            let dist = (t - head).abs();
            let half_width = 0.20;
            let glow = if dist < half_width {
                let k = 1.0 - dist / half_width;
                k * k * (3.0 - 2.0 * k)
            } else {
                0.0
            };
            let factor = 0.15 + 0.85 * glow;
            let c = palette[0];
            Rgb::new(
                (f32::from(c.r) * factor).round().clamp(0.0, 255.0) as u8,
                (f32::from(c.g) * factor).round().clamp(0.0, 255.0) as u8,
                (f32::from(c.b) * factor).round().clamp(0.0, 255.0) as u8,
            )
        }
        n => {
            let step = (cyc.floor() as usize) % n;
            let next = (step + 1) % n;
            let u = cyc.fract();
            // Wipe front moves smoothly from -0.15 to 1.15 across [0.0, 1.0].
            let front = -0.15 + u * 1.30;
            let feather = 0.14;
            let blend = ((front - t) / feather + 0.5).clamp(0.0, 1.0);
            let eased = blend * blend * (3.0 - 2.0 * blend);
            palette[step].lerp(palette[next], eased)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_coordinate_covers_all_five_sweep_directions() {
        // LeftToRight
        assert!((spatial_coordinate(0.0, 0.5, SweepDirection::LeftToRight) - 0.0).abs() < 1e-5);
        assert!((spatial_coordinate(0.8, 0.2, SweepDirection::LeftToRight) - 0.8).abs() < 1e-5);

        // RightToLeft
        assert!((spatial_coordinate(1.0, 0.5, SweepDirection::RightToLeft) - 0.0).abs() < 1e-5);
        assert!((spatial_coordinate(0.2, 0.5, SweepDirection::RightToLeft) - 0.8).abs() < 1e-5);

        // TopToBottom
        assert!((spatial_coordinate(0.5, 0.1, SweepDirection::TopToBottom) - 0.1).abs() < 1e-5);
        assert!((spatial_coordinate(0.5, 0.9, SweepDirection::TopToBottom) - 0.9).abs() < 1e-5);

        // BottomToTop
        assert!((spatial_coordinate(0.5, 0.9, SweepDirection::BottomToTop) - 0.1).abs() < 1e-5);
        assert!((spatial_coordinate(0.5, 0.1, SweepDirection::BottomToTop) - 0.9).abs() < 1e-5);

        // Radial: center = 0.0, corner = 1.0
        assert!((spatial_coordinate(0.5, 0.5, SweepDirection::Radial) - 0.0).abs() < 1e-5);
        assert!((spatial_coordinate(0.0, 0.0, SweepDirection::Radial) - 1.0).abs() < 1e-4);
        assert!((spatial_coordinate(1.0, 1.0, SweepDirection::Radial) - 1.0).abs() < 1e-4);
        let mid = spatial_coordinate(0.75, 0.5, SweepDirection::Radial);
        assert!(mid > 0.3 && mid < 0.4);
    }

    #[test]
    fn rotation_and_flip_orient_per_led_sampling_accurately() {
        let strip_0 = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 0, false);
        let (x0, y0) = sample_led_position(&strip_0, 0, 10);
        let (x9, y9) = sample_led_position(&strip_0, 9, 10);
        assert!(x0 < 0.5 && x9 > 0.5);
        assert!((y0 - 0.5).abs() < 1e-5 && (y9 - 0.5).abs() < 1e-5);

        // Reversing flips LED 0 and LED 9 exactly
        let strip_rev = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 0, true);
        let (rx0, _) = sample_led_position(&strip_rev, 0, 10);
        let (rx9, _) = sample_led_position(&strip_rev, 9, 10);
        assert!((rx0 - x9).abs() < 1e-5);
        assert!((rx9 - x0).abs() < 1e-5);

        // 90 deg rotates LED 0 -> top, LED 9 -> bottom
        let strip_90 = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 90, false);
        let (vx0, vy0) = sample_led_position(&strip_90, 0, 10);
        let (vx9, vy9) = sample_led_position(&strip_90, 9, 10);
        assert!((vx0 - 0.5).abs() < 1e-5 && (vx9 - 0.5).abs() < 1e-5);
        assert!(vy0 < 0.5 && vy9 > 0.5);

        // 270 deg points bottom -> top
        let strip_270 = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 270, false);
        let (_, uy0) = sample_led_position(&strip_270, 0, 10);
        let (_, uy9) = sample_led_position(&strip_270, 9, 10);
        assert!(uy0 > 0.5 && uy9 < 0.5);

        // Single-LED target always samples center
        let single = LayoutItem::new("led_c1", 0.2, 0.7, LayoutItemKind::Strip, 180, true);
        assert_eq!(sample_led_position(&single, 0, 1), (0.2, 0.7));
    }

    #[test]
    fn wave_crest_travels_in_physical_sweep_direction() {
        let red = Rgb::new(255, 0, 0);
        let blue = Rgb::new(0, 0, 255);
        let pal = [red, blue];

        // At time_phase = 0.0: spatial_t = 0.0 is red, spatial_t = 0.5 is blue
        assert_eq!(sample_spatial_wave_color(&pal, 0.0, 0.0), red);
        assert_eq!(sample_spatial_wave_color(&pal, 0.5, 0.0), blue);

        // At time_phase = 0.25: the red crest has moved forward to spatial_t = 0.25
        assert_eq!(sample_spatial_wave_color(&pal, 0.25, 0.25), red);
        assert_eq!(sample_spatial_wave_color(&pal, 0.75, 0.25), blue);

        // Sweep wipe moves strictly from t=0 to t=1 over one cycle
        let early_left = sample_spatial_sweep_color(&pal, 0.05, 0.25);
        let early_right = sample_spatial_sweep_color(&pal, 0.95, 0.25);
        assert!(early_left.b > early_left.r, "left should already be wiped to blue");
        assert!(early_right.r > early_right.b, "right should still be red");
    }

    #[test]
    fn default_layout_uses_header_name_hints_and_includes_gpu() {
        let headers = vec![
            HeaderInfo {
                id: "d_led1".into(),
                name: "5V ARGB 1".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 256,
            },
            HeaderInfo {
                id: "d_led2".into(),
                name: "5V ARGB 2".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 256,
            },
            HeaderInfo {
                id: "d_led3".into(),
                name: "5V ARGB 3".into(),
                kind: HeaderKind::Argb5V,
                default_led_count: 60,
                max_led_count: 256,
            },
            HeaderInfo {
                id: "led_c1".into(),
                name: "12V RGB".into(),
                kind: HeaderKind::Rgb12V,
                default_led_count: 1,
                max_led_count: 1,
            },
        ];
        let hcfgs = vec![
            HeaderConfig {
                id: "d_led1".into(),
                custom_name: Some("Bottom".into()),
                ..HeaderConfig::for_header(&headers[0])
            },
            HeaderConfig {
                id: "d_led2".into(),
                custom_name: Some("AIO".into()),
                ..HeaderConfig::for_header(&headers[1])
            },
            HeaderConfig {
                id: "d_led3".into(),
                custom_name: Some("TOP".into()),
                ..HeaderConfig::for_header(&headers[2])
            },
        ];
        let mut layout = LayoutConfig::default();
        layout.ensure_defaults(&headers, true, &hcfgs);

        let top = layout.item("d_led3").unwrap();
        let aio = layout.item("d_led2").unwrap();
        let gpu = layout.item(GPU_LAYOUT_ID).unwrap();
        let bot = layout.item("d_led1").unwrap();
        assert!(top.y < aio.y && aio.y < gpu.y && gpu.y < bot.y);
        assert_eq!(aio.kind, LayoutItemKind::Aio);
        assert_eq!(gpu.kind, LayoutItemKind::Gpu);
    }

    #[test]
    fn multi_fan_and_aio_scale_adjust_physical_led_sampling() {
        let bank = LayoutItem::new("d_led3", 0.5, 0.15, LayoutItemKind::Fan, 0, false)
            .with_fan_count(3)
            .with_scale(1.25);
        let (f0x, _) = sample_fan_center_position(&bank, 0);
        let (f1x, _) = sample_fan_center_position(&bank, 1);
        let (f2x, _) = sample_fan_center_position(&bank, 2);
        assert!(f0x < f1x && f1x < f2x);
        assert!((f1x - 0.5).abs() < 1e-4);

        // First fan's LEDs are physically to the left of the third fan's LEDs
        let (l0x, _) = sample_led_position(&bank, 0, 36);
        let (l35x, _) = sample_led_position(&bank, 35, 36);
        assert!(l0x < l35x);

        // Scaling length/width vs height adjusts physical span independently along the active axis
        let narrow = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 0, false)
            .with_size(0.6, 2.0);
        let wide = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 0, false)
            .with_size(2.0, 0.6);
        assert!(wide.effective_span() > narrow.effective_span());
        let (sx0, _) = sample_led_position(&narrow, 0, 10);
        let (bx0, _) = sample_led_position(&wide, 0, 10);
        assert!(bx0 < sx0);

        // When rotated 90 degrees (vertical), height (`scale_y`) controls the primary span
        let tall_vert = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 90, false)
            .with_size(0.6, 2.0);
        let short_vert = LayoutItem::new("d_led1", 0.5, 0.5, LayoutItemKind::Strip, 90, false)
            .with_size(2.0, 0.6);
        assert!(tall_vert.effective_span() > short_vert.effective_span());

        // AIO supports fan count (1 = pump block, 2-3 = radiator fans)
        let aio_rad = LayoutItem::new("d_led2", 0.5, 0.2, LayoutItemKind::Aio, 0, false)
            .with_fan_count(3);
        assert_eq!(aio_rad.effective_fan_count(), 3);
        assert!(aio_rad.effective_span() > 0.35);
    }

    #[test]
    fn fan_hub_add_group_and_remove_work_cleanly() {
        let mut layout = LayoutConfig::default();
        layout.items.push(LayoutItem::new(
            "d_led1",
            0.5,
            0.85,
            LayoutItemKind::Fan,
            0,
            false,
        ));
        let hub1 = layout.add_hub_fan("d_led1");
        let hub2 = layout.add_hub_fan("d_led1");
        assert_ne!(hub1, hub2);
        assert_eq!(layout.items_for_header("d_led1").len(), 3);
        assert!(layout.item(&hub1).unwrap().is_hub_fan());
        assert_eq!(layout.item(&hub1).unwrap().source_header_id(), "d_led1");

        // Primary header cannot be removed via remove_hub_fan
        assert!(!layout.remove_hub_fan("d_led1"));
        // Hub fan removes cleanly
        assert!(layout.remove_hub_fan(&hub1));
        assert_eq!(layout.items_for_header("d_led1").len(), 2);
    }

    #[test]
    fn remove_one_fan_decrements_chain_then_deletes_hub_only() {
        let mut layout = LayoutConfig::default();
        layout.items.push(
            LayoutItem::new("d_led1", 0.5, 0.85, LayoutItemKind::Fan, 0, false).with_fan_count(3),
        );
        assert!(layout.can_remove_one_fan("d_led1"));
        assert_eq!(
            layout.remove_one_fan("d_led1"),
            Some(RemoveOneFan::Decremented { remaining: 2 })
        );
        assert_eq!(layout.item("d_led1").unwrap().effective_fan_count(), 2);
        assert_eq!(
            layout.remove_one_fan("d_led1"),
            Some(RemoveOneFan::Decremented { remaining: 1 })
        );
        // Primary at 1 fan is not removable.
        assert!(!layout.can_remove_one_fan("d_led1"));
        assert_eq!(layout.remove_one_fan("d_led1"), None);
        assert!(layout.item("d_led1").is_some());

        let hub = layout.add_hub_fan("d_led1");
        layout
            .item_mut(&hub)
            .unwrap()
            .set_fan_count(2);
        assert_eq!(
            layout.remove_one_fan(&hub),
            Some(RemoveOneFan::Decremented { remaining: 1 })
        );
        assert_eq!(
            layout.remove_one_fan(&hub),
            Some(RemoveOneFan::RemovedHubItem)
        );
        assert!(layout.item(&hub).is_none());
        assert!(layout.item("d_led1").is_some());
        assert_eq!(layout.items_for_header("d_led1").len(), 1);
    }
}
