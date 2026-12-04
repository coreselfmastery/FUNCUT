// presets.js — text and motion presets, the FUNCUT look rebuilt for the browser.
// Each preset: {id, name, desc, make() -> partial clip fields}

export const PRESETS = [
  {
    id: 'funcut.title.card',
    tab: 'motion',
    name: 'funcut.title.card',
    desc: 'Full-frame title, zoom-in entrance',
    make: () => ({
      name: 'Title card',
      inAnim: 'zoom', outAnim: 'fade', animDur: 0.6, duration: 3.2,
      text: { content: 'THE TITLE', family: 'sans', weight: 900, size: 128, color: '#ffffff', bg: false, stroke: 0, shadow: true, align: 'center' },
    }),
  },
  {
    id: 'funcut.lower-third',
    tab: 'motion',
    name: 'funcut.lower-third',
    desc: 'Name + role plate, slides in from the left',
    make: () => ({
      name: 'Lower third',
      y: 0.28, inAnim: 'slide-left', outAnim: 'fade', animDur: 0.55, duration: 4,
      text: { content: 'Jane Creator\nVideo editor', family: 'sans', weight: 700, size: 54, color: '#ffffff', bg: true, bgColor: '#0568FD', bgAlpha: 0.85, stroke: 0, shadow: false, align: 'left', lineHeight: 1.25 },
    }),
  },
  {
    id: 'funcut.captions.pop',
    tab: 'motion',
    name: 'funcut.captions.pop',
    desc: 'The 2026 caption look — pop entrance, outline ink',
    make: () => ({
      name: 'Captions',
      y: 0.3, inAnim: 'pop', outAnim: 'fade', animDur: 0.45, duration: 2.4,
      text: { content: 'ALL CAPS ON THE HOOK', family: 'sans', weight: 900, size: 72, color: '#ffffff', bg: false, stroke: 7, strokeColor: '#000000', shadow: true, align: 'center' },
    }),
  },
  {
    id: 'funcut.stat.card',
    tab: 'motion',
    name: 'funcut.stat.card',
    desc: 'One big number over a label',
    make: () => ({
      name: 'Stat card',
      inAnim: 'pop', outAnim: 'fade', animDur: 0.5, duration: 3,
      text: { content: '92%\nof viewers stay', family: 'sans', weight: 900, size: 96, color: '#ffffff', bg: true, bgColor: '#101421', bgAlpha: 0.7, stroke: 0, shadow: true, align: 'center', lineHeight: 1.05 },
    }),
  },
  {
    id: 'funcut.chapter.numbered',
    tab: 'motion',
    name: 'funcut.chapter.numbered',
    desc: 'Kicker + big chapter title',
    make: () => ({
      name: 'Chapter',
      inAnim: 'slide-up', outAnim: 'fade', animDur: 0.55, duration: 3,
      text: { content: 'CHAPTER 01\nFirst light', family: 'sans', weight: 700, size: 64, color: '#8ab4ff', bg: false, stroke: 0, shadow: true, align: 'center', lineHeight: 1.4 },
    }),
  },
  {
    id: 'funcut.cta.endcard',
    tab: 'motion',
    name: 'funcut.cta.endcard',
    desc: 'The close — fade and settle',
    make: () => ({
      name: 'End card',
      inAnim: 'fade', outAnim: 'fade', animDur: 0.6, duration: 3.4,
      text: { content: 'Thanks for watching', family: 'sans', weight: 700, size: 88, color: '#ffffff', bg: true, bgColor: '#0b0d12', bgAlpha: 0.6, stroke: 0, shadow: false, align: 'center' },
    }),
  },
  // ── plain text tab ──
  {
    id: 'text.plain',
    tab: 'text',
    name: 'Plain text',
    desc: 'Centered, editable',
    make: () => ({ name: 'Text', text: { content: 'Plain text' } }),
  },
  {
    id: 'text.subtitle',
    tab: 'text',
    name: 'Subtitle line',
    desc: 'Bottom-centered caption',
    make: () => ({ name: 'Subtitle', y: 0.32, text: { content: 'A subtitle line', size: 54, weight: 700, stroke: 4, shadow: true } }),
  },
  {
    id: 'text.quote',
    tab: 'text',
    name: 'Pull quote',
    desc: 'Serif, with a plate',
    make: () => ({ name: 'Quote', text: { content: '“Make it look edited,\nnot assembled.”', family: 'serif', weight: 400, size: 72, bg: true, bgColor: '#151a26', bgAlpha: 0.75, shadow: false } }),
  },
  {
    id: 'text.mono.tag',
    tab: 'text',
    name: 'Mono tag',
    desc: 'Monospace corner tag',
    make: () => ({ name: 'Tag', x: -0.3, y: -0.32, text: { content: 'SCENE 01 / TAKE 2', family: 'mono', weight: 500, size: 34, color: '#9aa3b8', shadow: true } }),
  },
];
