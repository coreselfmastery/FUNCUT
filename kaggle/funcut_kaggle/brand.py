#!/usr/bin/env python3
"""The Studio's skin: the editor's own design system, in a browser.

Every colour is the editor's colour, read from the theme the Slint panes
wear — the dark ladder, the launch page's deeper cut, the hairlines the
value steps make, and the one accent the badges carry (#0568FD on #212123).
The type is the motion engine's own trio: Archivo for the loud words, Inter
for the working ones, JetBrains Mono for the numbers. No glass blur, no
drop-shadow pyramids, no gradient text, no rainbow — the flat plate and the
gold rule the motion cards wear, brought to the web.
"""

from __future__ import annotations

import base64
import os

# -- palette (theme.slint / dark.slint / accent.slint, verbatim values) -----

PALETTE = {
    "page": "#0e0e10",          # the launch page's near-black ground
    "panel": "#212123",         # panel chrome — the badge label colour
    "raised": "#2b2b2e",
    "well": "#19191b",
    "field": "#323235",
    "field_hover": "#3b3b3e",
    "field_active": "#46464a",
    "fg": "#f5f5f7",
    "fg_muted": "#a1a1a6",
    "fg_dim": "#8a8a90",
    "accent": "#0568FD",        # the FUNCUT blue the badges wear
    "accent_soft": "rgba(5,104,253,0.20)",
    "on_accent": "#ffffff",
    "green": "#30d158",
    "warning": "#ffb340",
    "danger": "#ff453a",
    "line": "rgba(255,255,255,0.10)",
    "line_strong": "rgba(255,255,255,0.20)",
    "ink": "#f4f1ea",           # the motion plate's warm paper ink
    "ink_muted": "#9a978e",
    "gold": "#d9a441",          # the motion cards' rule
    "cyan": "#4dd8ff",          # the entities' paint
    "plate": "rgba(12,13,16,0.92)",
}


def _logo_data_uri() -> str:
    """The mark, embedded — a Studio that starts before the clone is fine."""
    here = os.path.dirname(__file__)
    for candidate in (
        os.path.join(here, "..", "..", "assets", "icons", "concat_logo_128.png"),
        os.path.join(here, "..", "assets", "concat_logo_128.png"),
        "/kaggle/working/FUNCUT/assets/icons/concat_logo_128.png",
    ):
        if os.path.exists(candidate):
            with open(candidate, "rb") as handle:
                return "data:image/png;base64," + base64.b64encode(handle.read()).decode()
    return ""


def header_html(subtitle: str) -> str:
    """The Studio's masthead: the mark, the wordmark, the one-line promise."""
    logo = _logo_data_uri()
    mark = (f'<img class="fc-mark" src="{logo}" alt="FUNCUT mark"/>' if logo
            else '<div class="fc-mark fc-mark-fallback">FC</div>')
    return f"""
    <div class="fc-header">
      {mark}
      <div class="fc-title">
        <div class="fc-wordmark">FUNCUT <span>STUDIO</span></div>
        <div class="fc-subtitle">{subtitle}</div>
      </div>
      <div class="fc-kicker">KAGGLE &middot; 2&times;T4</div>
    </div>
    """


def kicker_html(text: str) -> str:
    """A small-caps mono kicker, the motion cards' label."""
    return f'<div class="fc-kicker-line"><span class="fc-kicker-text">{text}</span></div>'


def stat_html(items: list[tuple[str, str]]) -> str:
    """A row of the numbers that matter, mono, on the plate."""
    cells = "".join(
        f'<div class="fc-stat"><div class="fc-stat-value">{value}</div>'
        f'<div class="fc-stat-label">{label}</div></div>'
        for label, value in items
    )
    return f'<div class="fc-stats">{cells}</div>'


CSS = """
@import url('https://fonts.googleapis.com/css2?family=Archivo:wght@500;700;800;900&family=Inter:wght@400;500;600&family=JetBrains+Mono:wght@400;500;700&display=swap');

:root {
  --fc-page: #0e0e10; --fc-panel: #212123; --fc-raised: #2b2b2e; --fc-well: #19191b;
  --fc-field: #323235; --fc-field-hover: #3b3b3e; --fc-field-active: #46464a;
  --fc-fg: #f5f5f7; --fc-fg-muted: #a1a1a6; --fc-fg-dim: #8a8a90;
  --fc-accent: #0568FD; --fc-accent-soft: rgba(5,104,253,0.20); --fc-on-accent: #ffffff;
  --fc-green: #30d158; --fc-warning: #ffb340; --fc-danger: #ff453a;
  --fc-line: rgba(255,255,255,0.10); --fc-line-strong: rgba(255,255,255,0.20);
  --fc-ink: #f4f1ea; --fc-ink-muted: #9a978e; --fc-gold: #d9a441; --fc-cyan: #4dd8ff;
  --fc-plate: rgba(12,13,16,0.92);
  --fc-r: 7px; --fc-r-lg: 12px;
  --fc-ease: cubic-bezier(0.16,1,0.3,1);
}

/* -- the ground ---------------------------------------------------------- */
.gradio-container { background: var(--fc-page) !important; font-family: 'Inter', system-ui, sans-serif !important; color: var(--fc-fg) !important; max-width: 1240px !important; }
.gradio-container .tabitem, .gradio-container .block { background: transparent !important; }
footer { display: none !important; }

/* -- masthead ------------------------------------------------------------ */
.fc-header { display: flex; align-items: center; gap: 14px; padding: 18px 20px; margin-bottom: 6px;
  background: var(--fc-plate); border: 1px solid var(--fc-line); border-radius: var(--fc-r-lg);
  animation: fc-rise .6s var(--fc-ease) both; }
.fc-mark { width: 46px; height: 46px; border-radius: var(--fc-r); }
.fc-mark-fallback { display:flex; align-items:center; justify-content:center; background: var(--fc-accent);
  color: var(--fc-on-accent); font-family:'Archivo'; font-weight:800; }
.fc-wordmark { font-family: 'Archivo', sans-serif; font-weight: 800; font-size: 26px; letter-spacing: -0.02em; color: var(--fc-ink); line-height: 1.05; }
.fc-wordmark span { color: var(--fc-accent); font-weight: 700; }
.fc-subtitle { color: var(--fc-ink-muted); font-size: 13px; margin-top: 3px; }
.fc-kicker { margin-left: auto; font-family: 'JetBrains Mono', monospace; font-size: 11px;
  letter-spacing: 0.28em; color: var(--fc-gold); border: 1px solid var(--fc-line); padding: 6px 10px; border-radius: 999px; }

/* -- kicker line ---------------------------------------------------------- */
.fc-kicker-line { margin: 10px 0 2px; }
.fc-kicker-text { font-family: 'JetBrains Mono', monospace; font-size: 10px; letter-spacing: 0.32em;
  color: var(--fc-fg-dim); text-transform: uppercase; }

/* -- stat row --------------------------------------------------------------- */
.fc-stats { display: flex; gap: 12px; flex-wrap: wrap; margin: 8px 0; }
.fc-stat { flex: 1 1 120px; background: var(--fc-plate); border: 1px solid var(--fc-line);
  border-radius: var(--fc-r); padding: 10px 14px; }
.fc-stat-value { font-family: 'JetBrains Mono', monospace; font-size: 18px; color: var(--fc-ink); }
.fc-stat-label { font-size: 10px; letter-spacing: 0.18em; text-transform: uppercase; color: var(--fc-fg-dim); margin-top: 2px; }

/* -- tabs -------------------------------------------------------------------- */
.gradio-container .tab-nav { border-bottom: 1px solid var(--fc-line) !important; background: transparent !important; gap: 2px !important; }
.gradio-container .tab-nav button { font-family: 'Archivo', sans-serif !important; font-weight: 700 !important;
  font-size: 13px !important; letter-spacing: 0.01em; color: var(--fc-fg-muted) !important;
  background: transparent !important; border: none !important; border-bottom: 2px solid transparent !important;
  padding: 10px 16px !important; border-radius: 0 !important; }
.gradio-container .tab-nav button:hover { color: var(--fc-fg) !important; }
.gradio-container .tab-nav button.selected { color: var(--fc-ink) !important; border-bottom-color: var(--fc-accent) !important; background: transparent !important; }

/* -- panels and blocks -------------------------------------------------------- */
.gradio-container .form { background: var(--fc-panel) !important; border: 1px solid var(--fc-line) !important;
  border-radius: var(--fc-r-lg) !important; padding: 16px !important; }
.gradio-container .block-container { gap: 10px !important; }
.gradio-container .panel { background: var(--fc-panel) !important; border: 1px solid var(--fc-line) !important; }
.gradio-container fieldset { border-color: var(--fc-line) !important; }
.gradio-container .gap { gap: 10px !important; }

/* -- labels -------------------------------------------------------------------- */
.gradio-container label, .gradio-container .label-wrap span { color: var(--fc-fg-muted) !important;
  font-family: 'Inter', sans-serif !important; font-size: 12px !important; }
.gradio-container .label-wrap { padding: 0 0 4px !important; }

/* -- inputs --------------------------------------------------------------------- */
.gradio-container input[type="text"], .gradio-container textarea, .gradio-container select,
.gradio-container input[type="number"] {
  background: var(--fc-field) !important; border: 1px solid var(--fc-line) !important;
  color: var(--fc-fg) !important; border-radius: var(--fc-r) !important; font-family: 'Inter', sans-serif !important;
  transition: border-color .2s var(--fc-ease), background .2s var(--fc-ease) !important; }
.gradio-container input[type="text"]:focus, .gradio-container textarea:focus, .gradio-container select:focus {
  border-color: var(--fc-accent) !important; outline: none !important;
  box-shadow: 0 0 0 3px var(--fc-accent-soft) !important; }
.gradio-container textarea { font-size: 13px !important; line-height: 1.55 !important; }

/* -- the one louder button -------------------------------------------------------- */
.gradio-container .primary, .gradio-container .lg.primary { background: var(--fc-accent) !important;
  color: var(--fc-on-accent) !important; border: none !important; border-radius: var(--fc-r) !important;
  font-family: 'Archivo', sans-serif !important; font-weight: 700 !important; font-size: 14px !important;
  padding: 11px 22px !important; box-shadow: none !important;
  transition: filter .2s var(--fc-ease), transform .2s var(--fc-ease) !important; }
.gradio-container .primary:hover { filter: brightness(1.12) !important; }
.gradio-container .primary:active { transform: translateY(1px) !important; }
.gradio-container .secondary { background: var(--fc-raised) !important; color: var(--fc-fg) !important;
  border: 1px solid var(--fc-line) !important; border-radius: var(--fc-r) !important;
  font-family: 'Inter', sans-serif !important; font-weight: 500 !important;
  transition: border-color .2s var(--fc-ease) !important; }
.gradio-container .secondary:hover { border-color: var(--fc-line-strong) !important; }

/* -- radio / checkbox / sliders ------------------------------------------------------ */
.gradio-container .wrap label { color: var(--fc-fg-muted) !important; }
.gradio-container input[type="radio"]:checked, .gradio-container input[type="checkbox"]:checked { accent-color: var(--fc-accent) !important; }
.gradio-container .slider input { accent-color: var(--fc-accent) !important; }

/* -- tables / dataframes --------------------------------------------------------------- */
.gradio-container table { border-color: var(--fc-line) !important; }
.gradio-container thead th { background: var(--fc-well) !important; color: var(--fc-fg-dim) !important;
  font-family: 'JetBrains Mono', monospace !important; font-size: 10px !important; letter-spacing: 0.14em;
  text-transform: uppercase !important; }
.gradio-container tbody td { color: var(--fc-fg) !important; border-color: var(--fc-line) !important; }
.gradio-container tbody tr:hover td { background: var(--fc-accent-soft) !important; }

/* -- the log console -------------------------------------------------------------------- */
.fc-log textarea, .fc-log .prose { font-family: 'JetBrains Mono', monospace !important; font-size: 11.5px !important;
  background: #0a0a0c !important; color: #c8e6c9 !important; border: 1px solid var(--fc-line) !important;
  border-radius: var(--fc-r) !important; line-height: 1.6 !important; }

/* -- markdown inside ------------------------------------------------------------------- */
.gradio-container .prose { color: var(--fc-fg-muted) !important; font-size: 13px !important; }
.gradio-container .prose h1, .gradio-container .prose h2, .gradio-container .prose h3 {
  font-family: 'Archivo', sans-serif !important; color: var(--fc-ink) !important; }
.gradio-container .prose a { color: var(--fc-cyan) !important; }
.gradio-container .prose code { font-family: 'JetBrains Mono', monospace !important; color: var(--fc-gold) !important;
  background: var(--fc-well) !important; border-radius: 4px; padding: 1px 5px; }
.gradio-container .prose strong { color: var(--fc-ink) !important; }

/* -- accordion -------------------------------------------------------------------------- */
.gradio-container .accordion { border: 1px solid var(--fc-line) !important; border-radius: var(--fc-r) !important;
  background: var(--fc-well) !important; }
.gradio-container .accordion .label-wrap { color: var(--fc-fg-muted) !important; }

/* -- video and gallery ------------------------------------------------------------------- */
.gradio-container .gallery, .gradio-container .grid-wrap { background: var(--fc-well) !important;
  border: 1px solid var(--fc-line) !important; border-radius: var(--fc-r-lg) !important; }

/* -- rise, once, quietly -------------------------------------------------------------------- */
@keyframes fc-rise { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: translateY(0); } }
"""
