//! The icons, from Lucide 0.460.0 (ISC, see fonts/LUCIDE.txt) but for "bone", each as one path in a square of 24.
//! Circles and rectangles of the originals are written as paths too, so that there is one way to draw them.

use std::collections::HashMap;
use std::sync::OnceLock;

use eframe::egui::{
    Color32, ColorImage, Id, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2,
};
use kurbo::{BezPath, PathEl};

use crate::brands;

/// The logo, site/logo.svg in the square of 24. It is filled, as the marks of agents are.
const LOGO: &str = "M7.2 2.04A2.72 2.72 0 1 1 9.12 6.35L9.12 17.65A2.72 2.72 0 1 1 7.2 21.96A2.72 2.72 0 1 1 5.28 17.65L5.28 6.35A2.72 2.72 0 1 1 7.2 2.04ZM13.94 10.91A2.16 2.16 0 0 1 11.1 7.65L18.14 1.49A2.16 2.16 0 0 1 20.98 4.75ZM11.1 16.35A2.16 2.16 0 0 1 13.94 13.09L20.98 19.25A2.16 2.16 0 0 1 18.14 22.51Z";

const ICONS: &[(&str, &str)] = &[
    (
        "align-left",
        "M8 14h5a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-5a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z M8 4h12a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z M2 2v20",
    ),
    (
        "align-middle",
        "M12 2v20 M8 10H4a2 2 0 0 1-2-2V6c0-1.1.9-2 2-2h4 M16 10h4a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2h-4 M8 20H7a2 2 0 0 1-2-2v-2c0-1.1.9-2 2-2h1 M16 14h1a2 2 0 0 1 2 2v2a2 2 0 0 1-2 2h-1",
    ),
    (
        "align-right",
        "M4 4h12a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z M11 14h5a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-5a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z M22 22V2",
    ),
    (
        "align-top",
        "M6 6h2a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2Z M16 6h2a2 2 0 0 1 2 2v5a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-5a2 2 0 0 1 2 -2Z M22 2H2",
    ),
    (
        "align-centre",
        "M2 12h20 M10 16v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-4 M10 8V4a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v4 M20 16v1a2 2 0 0 1-2 2h-2a2 2 0 0 1-2-2v-1 M14 8V7c0-1.1.9-2 2-2h2a2 2 0 0 1 2 2v1",
    ),
    (
        "align-bottom",
        "M6 2h2a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2Z M16 9h2a2 2 0 0 1 2 2v5a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-5a2 2 0 0 1 2 -2Z M22 22H2",
    ),
    (
        "gaps-across",
        "M6 5h2a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z M16 7h2a2 2 0 0 1 2 2v6a2 2 0 0 1 -2 2h-2a2 2 0 0 1 -2 -2v-6a2 2 0 0 1 2 -2Z M17 22v-5 M17 7V2 M7 22v-3 M7 5V2",
    ),
    (
        "gaps-down",
        "M22 17h-3 M22 7h-5 M5 17H2 M7 7H2 M7 14h10a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z M9 4h6a2 2 0 0 1 2 2v2a2 2 0 0 1 -2 2h-6a2 2 0 0 1 -2 -2v-2a2 2 0 0 1 2 -2Z",
    ),
    (
        "share",
        "M4 12v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8 M16 6l-4-4-4 4 M12 2v13",
    ),
    (
        "scan",
        "M3 7V5a2 2 0 0 1 2-2h2 M17 3h2a2 2 0 0 1 2 2v2 M21 17v2a2 2 0 0 1-2 2h-2 M7 21H5a2 2 0 0 1-2-2v-2",
    ),
    (
        "squares-unite",
        "M4 16a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3a1 1 0 0 0 1 1h3a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2v-3a1 1 0 0 0-1-1z",
    ),
    (
        "squares-subtract",
        "M10 22a2 2 0 0 1-2-2 M16 22h-2 M16 4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v10a2 2 0 0 0 2 2h3a1 1 0 0 0 1-1v-5a2 2 0 0 1 2-2h5a1 1 0 0 0 1-1z M20 8a2 2 0 0 1 2 2 M22 14v2 M22 20a2 2 0 0 1-2 2",
    ),
    (
        "squares-intersect",
        "M10 22a2 2 0 0 1-2-2 M14 2a2 2 0 0 1 2 2 M16 22h-2 M2 10V8 M2 4a2 2 0 0 1 2-2 M20 8a2 2 0 0 1 2 2 M22 14v2 M22 20a2 2 0 0 1-2 2 M4 16a2 2 0 0 1-2-2 M8 10a2 2 0 0 1 2-2h5a1 1 0 0 1 1 1v5a2 2 0 0 1-2 2H9a1 1 0 0 1-1-1z M8 2h2",
    ),
    (
        "bring-to-front",
        "M10 8h4a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-4a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2Z M4 10a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2 M14 20a2 2 0 0 0 2 2h4a2 2 0 0 0 2-2v-4a2 2 0 0 0-2-2",
    ),
    (
        "send-to-back",
        "M16 14h4a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-4a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2Z M4 2h4a2 2 0 0 1 2 2v4a2 2 0 0 1 -2 2h-4a2 2 0 0 1 -2 -2v-4a2 2 0 0 1 2 -2Z M7 14v1a2 2 0 0 0 2 2h1 M14 7h1a2 2 0 0 1 2 2v1",
    ),
    (
        "ungroup",
        "M6 4h6a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1Z M12 14h6a1 1 0 0 1 1 1v4a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-4a1 1 0 0 1 1 -1Z",
    ),
    (
        "group",
        "M3 7V5c0-1.1.9-2 2-2h2 M17 3h2c1.1 0 2 .9 2 2v2 M21 17v2c0 1.1-.9 2-2 2h-2 M7 21H5c-1.1 0-2-.9-2-2v-2 M8 7h5a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1Z M11 12h5a1 1 0 0 1 1 1v3a1 1 0 0 1 -1 1h-5a1 1 0 0 1 -1 -1v-3a1 1 0 0 1 1 -1Z",
    ),
    (
        "hexagon",
        "M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z",
    ),
    (
        "lock",
        "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2Z M7 11V7a5 5 0 0 1 10 0v4",
    ),
    (
        "lock-open",
        "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-7a2 2 0 0 1 2 -2Z M7 11V7a5 5 0 0 1 9.9-1",
    ),
    (
        "pen-tool",
        "M15.707 21.293a1 1 0 0 1-1.414 0l-1.586-1.586a1 1 0 0 1 0-1.414l5.586-5.586a1 1 0 0 1 1.414 0l1.586 1.586a1 1 0 0 1 0 1.414z M0 0m18 13-1.375-6.874a1 1 0 0 0-.746-.776L3.235 2.028a1 1 0 0 0-1.207 1.207L5.35 15.879a1 1 0 0 0 .776.746L13 18 M0 0m2.3 2.3 7.286 7.286 M9 11a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
    ),
    (
        "pencil",
        "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z M0 0m15 5 4 4",
    ),
    ("slash", "M22 2 2 22"),
    (
        "sun",
        "M8 12a4 4 0 1 0 8 0a4 4 0 1 0 -8 0Z M12 2v2 M12 20v2 M4.93 4.93L6.34 6.34 M17.66 17.66L19.07 19.07 M2 12h2 M20 12h2 M6.34 17.66L4.93 19.07 M19.07 4.93L17.66 6.34",
    ),
    (
        "trash-2",
        "M3 6h18 M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6 M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2 M10 11v6 M14 11v6",
    ),
    ("arrow-down", "M12 5v14 M0 0m19 12-7 7-7-7"),
    ("arrow-left", "M0 0m12 19-7-7 7-7 M19 12H5"),
    ("arrow-right", "M5 12h14 M13 6l6 6-6 6"),
    ("arrow-up", "M0 0m5 12 7-7 7 7 M12 19V5"),
    (
        "bone",
        "M3.4 18a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0Z M15.4 6a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0Z M8 16L16 8",
    ),
    (
        "bot",
        "M12 8V4H8 M6 8h12a2 2 0 0 1 2 2v8a2 2 0 0 1 -2 2h-12a2 2 0 0 1 -2 -2v-8a2 2 0 0 1 2 -2Z M2 14h2 M20 14h2 M15 13v2 M9 13v2",
    ),
    (
        "clip",
        "M5 5h14a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z M10 9L15 12L10 15Z",
    ),
    (
        "grid",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z M3 9h18 M3 15h18 M9 3v18 M15 3v18",
    ),
    (
        "pointer",
        "M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z",
    ),
    (
        "square-dashed",
        "M5 3a2 2 0 0 0-2 2 M19 3a2 2 0 0 1 2 2 M21 19a2 2 0 0 1-2 2 M5 21a2 2 0 0 1-2-2 M9 3h1 M9 21h1 M14 3h1 M14 21h1 M3 9v1 M21 9v1 M3 14v1 M21 14v1",
    ),
    ("curve", "M3 20c6 0 6-16 18-16"),
    ("clock", "M3 12a9 9 0 1 0 18 0a9 9 0 1 0 -18 0Z M12 7v5l3 2"),
    (
        "copy",
        "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1 -2 2h-10a2 2 0 0 1 -2 -2v-10a2 2 0 0 1 2 -2Z M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
    ),
    (
        "history",
        "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5 M12 7v5l4 2",
    ),
    (
        "house",
        "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8 M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    ),
    ("loader", "M21 12a9 9 0 1 1-6.219-8.56"),
    (
        "panel-right",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z M15 3v18",
    ),
    (
        "shield",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z",
    ),
    (
        "shield-question",
        "M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z M9.1 9a3 3 0 0 1 5.82 1c0 2-3 3-3 3 M12 17h.01",
    ),
    (
        "square-pen",
        "M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7 M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z",
    ),
    ("chevron-down", "M0 0m6 9 6 6 6-6"),
    ("chevron-left", "M0 0m15 18-6-6 6-6"),
    ("chevron-up", "M0 0m18 15-6-6-6 6"),
    ("chevron-right", "M0 0m9 18 6-6-6-6"),
    (
        "clapperboard",
        "M20.2 6 3 11l-.9-2.4c-.3-1.1.3-2.2 1.3-2.5l13.5-4c1.1-.3 2.2.3 2.5 1.3Z M0 0m6.2 5.3 3.1 3.9 M0 0m12.4 3.4 3.1 4 M3 11h18v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z",
    ),
    ("circle", "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z"),
    (
        "circle-check",
        "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z M0 0m9 12 2 2 4-4",
    ),
    (
        "circle-x",
        "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z M0 0m15 9-6 6 M0 0m9 9 6 6",
    ),
    (
        "clipboard-copy",
        "M9 2h6a1 1 0 0 1 1 1v2a1 1 0 0 1 -1 1h-6a1 1 0 0 1 -1 -1v-2a1 1 0 0 1 1 -1Z M8 4H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2 M16 4h2a2 2 0 0 1 2 2v4 M21 14H11 M0 0m15 10-4 4 4 4",
    ),
    (
        "diamond",
        "M2.7 10.3a2.41 2.41 0 0 0 0 3.41l7.59 7.59a2.41 2.41 0 0 0 3.41 0l7.59-7.59a2.41 2.41 0 0 0 0-3.41l-7.59-7.59a2.41 2.41 0 0 0-3.41 0Z",
    ),
    (
        "eye",
        "M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0 M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
    ),
    (
        "eye-off",
        "M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49 M14.084 14.158a3 3 0 0 1-4.242-4.242 M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143 M0 0m2 2 20 20",
    ),
    (
        "film",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z M7 3v18 M3 7.5h4 M3 12h18 M3 16.5h4 M17 3v18 M17 7.5h4 M17 16.5h4",
    ),
    (
        "pen-tool",
        "M15.707 21.293a1 1 0 0 1-1.414 0l-1.586-1.586a1 1 0 0 1 0-1.414l5.586-5.586a1 1 0 0 1 1.414 0l1.586 1.586a1 1 0 0 1 0 1.414z M0 0m18 13-1.375-6.874a1 1 0 0 0-.746-.776L3.235 2.028a1 1 0 0 0-1.207 1.207L5.35 15.879a1 1 0 0 0 .776.746L13 18 M0 0m2.3 2.3 7.286 7.286 M9 11a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
    ),
    (
        "sparkles",
        "M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z M20 3v4 M22 5h-4 M4 17v2 M5 18H3",
    ),
    (
        "square",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z",
    ),
    (
        "flag",
        "M4 15s1-1 4-1 5 2 8 2 4-1 4-1V3s-1 1-4 1-5-2-8-2-4 1-4 1z M4 22V15",
    ),
    (
        "flip-horizontal-2",
        "M0 0m3 7 5 5-5 5V7 M0 0m21 7-5 5 5 5V7 M12 20v2 M12 14v2 M12 8v2 M12 2v2",
    ),
    (
        "folder",
        "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
    ),
    (
        "folder-open",
        "M0 0m6 14 1.5-2.9A2 2 0 0 1 9.24 10H20a2 2 0 0 1 1.94 2.5l-1.54 6a2 2 0 0 1-1.95 1.5H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h3.9a2 2 0 0 1 1.69.9l.81 1.2a2 2 0 0 0 1.67.9H18a2 2 0 0 1 2 2v2",
    ),
    (
        "footprints",
        "M4 16v-2.38C4 11.5 2.97 10.5 3 8c.03-2.72 1.49-6 4.5-6C9.37 2 10 3.8 10 5.5c0 3.11-2 5.66-2 8.68V16a2 2 0 1 1-4 0Z M20 20v-2.38c0-2.12 1.03-3.12 1-5.62-.03-2.72-1.49-6-4.5-6C14.63 6 14 7.8 14 9.5c0 3.11 2 5.66 2 8.68V20a2 2 0 1 0 4 0Z M16 17h4 M4 13h4",
    ),
    (
        "gamepad-2",
        "M6 11L10 11 M8 9L8 13 M15 12L15.01 12 M18 10L18.01 10 M17.32 5H6.68a4 4 0 0 0-3.978 3.59c-.006.052-.01.101-.017.152C2.604 9.416 2 14.456 2 16a3 3 0 0 0 3 3c1 0 1.5-.5 2-1l1.414-1.414A2 2 0 0 1 9.828 16h4.344a2 2 0 0 1 1.414.586L17 18c.5.5 1 1 2 1a3 3 0 0 0 3-3c0-1.545-.604-6.584-.685-7.258-.007-.05-.011-.1-.017-.151A4 4 0 0 0 17.32 5z",
    ),
    (
        "image",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1 -2 2h-14a2 2 0 0 1 -2 -2v-14a2 2 0 0 1 2 -2Z M7 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z M0 0m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
    ),
    (
        "image-plus",
        "M16 5h6 M19 2v6 M21 11.5V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h7.5 M0 0m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21 M7 9a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z",
    ),
    (
        "info",
        "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z M12 16v-4 M12 8h.01",
    ),
    (
        "keyboard",
        "M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2Z M10 8h.01 M12 12h.01 M14 8h.01 M16 12h.01 M18 8h.01 M6 8h.01 M7 16h10 M8 12h.01",
    ),
    (
        "maximize",
        "M8 3H5a2 2 0 0 0-2 2v3 M21 8V5a2 2 0 0 0-2-2h-3 M3 16v3a2 2 0 0 0 2 2h3 M16 21h3a2 2 0 0 0 2-2v-3",
    ),
    ("minus", "M5 12h14"),
    (
        "pause",
        "M15 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1Z M7 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1 -1 1h-2a1 1 0 0 1 -1 -1v-14a1 1 0 0 1 1 -1Z",
    ),
    ("play", "M6 3L20 12L6 21L6 3Z"),
    (
        "palette",
        "M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z M13 6.5a.5.5 0 1 0 1 0a.5.5 0 1 0 -1 0Z M17 10.5a.5.5 0 1 0 1 0a.5.5 0 1 0 -1 0Z M8 7.5a.5.5 0 1 0 1 0a.5.5 0 1 0 -1 0Z M6 12.5a.5.5 0 1 0 1 0a.5.5 0 1 0 -1 0Z",
    ),
    ("plus", "M5 12h14 M12 5v14"),
    (
        "redo-2",
        "M0 0m15 14 5-5-5-5 M20 9H9.5A5.5 5.5 0 0 0 4 14.5A5.5 5.5 0 0 0 9.5 20H13",
    ),
    (
        "save",
        "M15.2 3a2 2 0 0 1 1.4.6l3.8 3.8a2 2 0 0 1 .6 1.4V19a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z M17 21v-7a1 1 0 0 0-1-1H8a1 1 0 0 0-1 1v7 M7 3v4a1 1 0 0 0 1 1h7",
    ),
    (
        "settings",
        "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z M9 12a3 3 0 1 0 6 0a3 3 0 1 0 -6 0Z",
    ),
    ("skip-back", "M19 20L9 12L19 4L19 20Z M5 19L5 5"),
    (
        "sliders-horizontal",
        "M21 4h-7 M10 4H3 M21 12h-9 M8 12H3 M21 20h-5 M12 20H3 M14 2v4 M8 10v4 M16 18v4",
    ),
    (
        "smile",
        "M2 12a10 10 0 1 0 20 0a10 10 0 1 0 -20 0Z M8 14s1.5 2 4 2 4-2 4-2 M9 9L9.01 9 M15 9L15.01 9",
    ),
    (
        "sparkle",
        "M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z",
    ),
    (
        "spline",
        "M17 5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z M3 19a2 2 0 1 0 4 0a2 2 0 1 0 -4 0Z M5 17A12 12 0 0 1 17 5",
    ),
    (
        "triangle-alert",
        "M0 0m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3 M12 9v4 M12 17h.01",
    ),
    (
        "rotate-ccw",
        "M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8 M3 3v5h5",
    ),
    (
        "undo-2",
        "M9 14 4 9l5-5 M4 9h10.5a5.5 5.5 0 0 1 5.5 5.5a5.5 5.5 0 0 1-5.5 5.5H11",
    ),
    (
        "external-link",
        "M15 3h6v6 M10 14 21 3 M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6",
    ),
    ("check", "M20 6 9 17l-5-5"),
    ("type", "M4 7V4h16v3 M9 20h6 M12 4v16"),
    ("text-left", "M15 12H3 M17 18H3 M21 6H3"),
    ("text-centre", "M17 12H7 M19 18H5 M21 6H3"),
    ("text-right", "M21 12H9 M21 18H7 M21 6H3"),
    ("x", "M18 6 6 18 M0 0m6 6 12 12"),
    (
        "waves",
        "M2 6c.6.5 1.2 1 2.5 1C7 7 7 5 9.5 5c2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1 M2 12c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1 M2 18c.6.5 1.2 1 2.5 1 2.5 0 2.5-2 5-2 2.6 0 2.4 2 5 2 2.5 0 2.5-2 5-2 1.3 0 1.9.5 2.5 1",
    ),
];

type Lines = Vec<(Vec<Pos2>, bool)>;

/// Every icon as lines, in its square of 24.
fn lines(name: &str) -> &'static Lines {
    static ALL: OnceLock<HashMap<&str, Lines>> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        ICONS
            .iter()
            .map(|(name, path)| (*name, read(path)))
            .collect()
    });
    all.get(name)
        .unwrap_or_else(|| panic!("there is no icon {name}"))
}

fn read(path: &str) -> Lines {
    let path = BezPath::from_svg(path).expect("the icons are part of the program");
    let mut out: Lines = vec![];
    kurbo::flatten(path, 0.03, |part| match part {
        PathEl::MoveTo(p) => out.push((vec![pos2(p.x as f32, p.y as f32)], false)),
        PathEl::LineTo(p) => {
            let line = &mut out.last_mut().expect("a path begins with a move").0;
            line.push(pos2(p.x as f32, p.y as f32));
        }
        PathEl::ClosePath => out.last_mut().expect("a path begins with a move").1 = true,
        _ => {}
    });
    // A path that begins with a step from 0, 0 leaves a point there.
    out.retain(|line| line.0.len() > 1);
    out
}

/// `size` px high and wide. A name like `@goose` is the sign of that agent.
pub fn icon(p: &Painter, middle: Pos2, name: &str, size: f32, color: Color32) {
    match name.strip_prefix('@') {
        Some("bonekit") => icon_with(p, middle, "logo", size, 1.6, color),
        Some(id) if brands::path(id).is_some() => stamp(p, middle, name, size, 0.0, true, color),
        Some(id) => brands::letter(p, middle, id, size, color),
        None => icon_with(p, middle, name, size, 1.6, color),
    }
}

/// With lines of this width in the square of 24. Each icon is painted once for every size, into a small picture that
/// takes the colour when it is shown: lines of egui have neither round ends nor round corners.
pub fn icon_with(p: &Painter, middle: Pos2, name: &str, size: f32, wide: f32, color: Color32) {
    stamp(p, middle, name, size, wide, false, color);
}

/// The same with everything inside its lines filled.
pub fn icon_full(p: &Painter, middle: Pos2, name: &str, size: f32, color: Color32) {
    stamp(p, middle, name, size, 1.6, true, color);
}

/// The logo, `size` px high and wide.
pub fn logo(p: &Painter, middle: Pos2, size: f32, color: Color32) {
    stamp(p, middle, "logo", size, 0.0, true, color);
}

fn stamp(p: &Painter, middle: Pos2, name: &str, size: f32, wide: f32, full: bool, color: Color32) {
    let zoom = p.ctx().pixels_per_point();
    let side = (size * zoom).round().max(1.0);
    let id = Id::unique(("icon", name, side as u32, wide.to_bits(), full));
    let known = p.ctx().data(|d| d.get_temp::<TextureHandle>(id));
    let picture = known.unwrap_or_else(|| {
        let pixels = match name.strip_prefix('@').and_then(brands::path) {
            Some(path) => fill(&read(&path), side as usize),
            None if name == "logo" => fill(&read(LOGO), side as usize),
            None => paint(lines(name), side as usize, wide, full),
        };
        let options = TextureOptions::NEAREST;
        let new = p
            .ctx()
            .load_texture(format!("icon {name}"), pixels, options);
        p.ctx().data_mut(|d| d.insert_temp(id, new.clone()));
        new
    });
    let corner = (middle.to_vec2() * zoom - Vec2::splat(side / 2.0)).round() / zoom;
    let place = Rect::from_min_size(corner.to_pos2(), Vec2::splat(side / zoom));
    let all = Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.0));
    p.image(picture.id(), place, all, color);
}

/// How much of each pixel lies within the lines, from how far its middle is from the nearest of them.
fn paint(lines: &Lines, side: usize, wide: f32, full: bool) -> ColorImage {
    let k = side as f32 / 24.0;
    let half = wide * k / 2.0;
    let parts: Vec<[Pos2; 2]> = lines
        .iter()
        .flat_map(|(line, closed)| {
            let back = closed.then(|| [line[line.len() - 1], line[0]]);
            line.array_windows().copied().chain(back)
        })
        .map(|ends| ends.map(|q| q * k))
        .collect();
    let far = |at: Pos2| {
        let one = |[a, b]: &[Pos2; 2]| {
            let (way, to) = (*b - *a, at - *a);
            let t = (to.dot(way) / way.length_sq().max(1e-6)).clamp(0.0, 1.0);
            (to - way * t).length()
        };
        parts.iter().map(one).fold(f32::MAX, f32::min)
    };
    // A ray to the right leaves a closed line an odd number of times from inside.
    let inside = |at: Pos2| {
        let over = parts.iter().filter(|[a, b]| {
            (a.y > at.y) != (b.y > at.y) && at.x < a.x + (b.x - a.x) * (at.y - a.y) / (b.y - a.y)
        });
        over.count() % 2 == 1
    };
    let shade = |i: usize| {
        let at = pos2((i % side) as f32 + 0.5, (i / side) as f32 + 0.5);
        let part = match full && inside(at) {
            true => 1.0,
            false => (half + 0.5 - far(at)).clamp(0.0, 1.0),
        };
        Color32::from_white_alpha((part * 255.0).round() as u8)
    };
    ColorImage::new([side; 2], (0..side * side).map(shade).collect())
}

/// What lies inside closed lines, with soft edges: 16 points in each pixel are looked at.
fn fill(lines: &Lines, side: usize) -> ColorImage {
    const EACH: usize = 4;
    let fine = side * EACH;
    let k = fine as f32 / 24.0;
    let mut count = vec![0u8; side * side];
    for row in 0..fine {
        let y = (row as f32 + 0.5) / k;
        let mut over: Vec<f32> = vec![];
        for (line, _) in lines {
            let back = [line[line.len() - 1], line[0]];
            let ends = line.array_windows().copied().chain([back]);
            let cut = ends.filter(|[a, b]| (a.y > y) != (b.y > y));
            over.extend(cut.map(|[a, b]| a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y)));
        }
        over.sort_unstable_by(f32::total_cmp);
        // Inside is between the first and the second, the third and the fourth, and so on.
        for part in over.as_chunks::<2>().0 {
            let [from, to] =
                [part[0], part[1]].map(|x| ((x * k).round().max(0.0) as usize).min(fine));
            for x in from..to {
                count[row / EACH * side + x / EACH] += 1;
            }
        }
    }
    let shade = |n: u8| Color32::from_white_alpha((u32::from(n) * 255 / 16) as u8);
    ColorImage::new([side; 2], count.into_iter().map(shade).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_can_be_drawn() {
        for (name, _) in ICONS {
            let points = lines(name).iter().flat_map(|l| &l.0);
            let inside = |q: &Pos2| (0.0..=24.0).contains(&q.x) && (0.0..=24.0).contains(&q.y);
            assert!(
                points.clone().count() > 1 && points.clone().all(inside),
                "{name}"
            );
        }
    }
}
