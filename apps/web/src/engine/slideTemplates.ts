import type { FrameItemDto } from './types';

export type SlideLayoutId =
  | 'title'
  | 'two-col'
  | 'metrics'
  | 'section'
  | 'blank';

export interface SlideLayoutOption {
  id: SlideLayoutId;
  label: string;
  desc: string;
}

export const SLIDE_LAYOUTS: SlideLayoutOption[] = [
  { id: 'title', label: 'Title Cover', desc: 'Judul besar & subjudul' },
  { id: 'two-col', label: 'Two Columns', desc: 'Dua kartu perbandingan' },
  { id: 'metrics', label: 'Metrics / KPI', desc: 'Tiga kartu angka utama' },
  { id: 'section', label: 'Section Break', desc: 'Pemisah bab gelap' },
  { id: 'blank', label: 'Blank 16:9', desc: 'Slide kosong 1280×720' }
];

export const SLIDE_W = 1280;
export const SLIDE_H = 720;

/** Generate DSL for a single 16:9 (1280x720) presentation slide */
export function buildSlideDsl(
  layout: SlideLayoutId,
  slideNumber: number,
  darkTheme = false
): string {
  const numStr = String(slideNumber).padStart(2, '0');
  const bg = darkTheme ? '#11131C' : '#FFFFFF';
  const cardBg = darkTheme ? '#1B1E2E' : '#F6F7FA';
  const cardStroke = darkTheme ? '#2C314A' : '#E5E7EB';
  const textPrimary = darkTheme ? '#F8FAFC' : '#111827';
  const textMuted = darkTheme ? '#94A3B8' : '#6B7280';

  switch (layout) {
    case 'title':
      return `frame "Slide ${numStr} — Cover" w=${SLIDE_W} h=${SLIDE_H} layout=column padding=96 gap=24 justify=center fill=${bg} stroke=${cardStroke} stroke_w=1 {
  card "Badge" w=260 h=40 layout=row px=20 py=8 items=center justify=center fill=#0D99FF radius=999 {
    text "PRESENTATION DECK" w=220 fill=#FFFFFF size=13 weight=700 align=center
  }
  text "Judul Presentasi Utama\\nYang Jelas & Berdampak" w=1040 fill=${textPrimary} size=58 weight=700 lh=1.14
  text "Tambahkan ringkasan singkat, nama pembicara, atau tanggal presentasi di sini." w=960 fill=${textMuted} size=22 weight=400 lh=1.5
}`;

    case 'two-col':
      return `frame "Slide ${numStr} — Two Columns" w=${SLIDE_W} h=${SLIDE_H} layout=column padding=72 gap=36 fill=${bg} stroke=${cardStroke} stroke_w=1 {
  column "Header" w=fill h=auto gap=10 {
    text "SLIDE ${numStr}" w=300 fill=#0D99FF size=14 weight=700
    text "Perbandingan Konsep & Solusi" w=960 fill=${textPrimary} size=40 weight=700
  }
  row "Columns" w=fill h=auto gap=32 {
    card "Left Card" w=fill h=420 layout=column padding=36 gap=18 fill=${cardBg} stroke=${cardStroke} stroke_w=1 radius=16 {
      text "01 / Masalah Utama" w=fill fill=#0D99FF size=16 weight=700
      text "Alur Kerja Terpecah" w=fill fill=${textPrimary} size=26 weight=700
      text "Tim desain dan presentasi sering\\nberpindah-pindah aplikasi, membuat\\naset tidak konsisten & boros waktu." w=fill fill=${textMuted} size=18 lh=1.6
    }
    card "Right Card" w=fill h=420 layout=column padding=36 gap=18 fill=${cardBg} stroke=${cardStroke} stroke_w=1 radius=16 {
      text "02 / Pendekatan Kinetix" w=fill fill=#10B981 size=16 weight=700
      text "Satu Studio Terpadu" w=fill fill=${textPrimary} size=26 weight=700
      text "Desain UI, prototipe interaktif,\\ndan slide presentasi 16:9 dalam\\nsatu kanvas yang siap tayang." w=fill fill=${textMuted} size=18 lh=1.6
    }
  }
}`;

    case 'metrics':
      return `frame "Slide ${numStr} — Metrics" w=${SLIDE_W} h=${SLIDE_H} layout=column padding=72 gap=40 fill=${bg} stroke=${cardStroke} stroke_w=1 {
  column "Header" w=fill h=auto gap=10 {
    text "KEY METRICS" w=300 fill=#0D99FF size=14 weight=700
    text "Pertumbuhan & Pencapaian Kuartal Ini" w=980 fill=${textPrimary} size=40 weight=700
  }
  row "KPI Grid" w=fill h=auto gap=28 {
    card "KPI 1" w=fill h=380 layout=column padding=32 gap=16 justify=center fill=${cardBg} stroke=${cardStroke} stroke_w=1 radius=16 {
      text "PENGGUNA AKTIF" w=fill fill=${textMuted} size=14 weight=600
      text "148K+" w=fill fill=#0D99FF size=56 weight=700
      text "+42% dibanding kuartal lalu" w=fill fill=${textMuted} size=15
    }
    card "KPI 2" w=fill h=380 layout=column padding=32 gap=16 justify=center fill=${cardBg} stroke=${cardStroke} stroke_w=1 radius=16 {
      text "KECEPATAN KANVAS" w=fill fill=${textMuted} size=14 weight=600
      text "144 FPS" w=fill fill=#10B981 size=56 weight=700
      text "Stabil di 300.000+ elemen" w=fill fill=${textMuted} size=15
    }
    card "KPI 3" w=fill h=380 layout=column padding=32 gap=16 justify=center fill=${cardBg} stroke=${cardStroke} stroke_w=1 radius=16 {
      text "KEPUASAN TIM" w=fill fill=${textMuted} size=14 weight=600
      text "99.4%" w=fill fill=#F59E0B size=56 weight=700
      text "Penilaian dari 2.400 tim" w=fill fill=${textMuted} size=15
    }
  }
}`;

    case 'section':
      return `frame "Slide ${numStr} — Section" w=${SLIDE_W} h=${SLIDE_H} layout=column padding=96 gap=20 items=center justify=center fill=#11131C stroke=#262A40 stroke_w=1 {
  text "BAGIAN ${numStr}" fill=#0D99FF size=16 weight=700 align=center
  text "Bab Baru Dimulai Di Sini" fill=#FFFFFF size=56 weight=700 align=center
  text "Gunakan slide pemisah ini untuk transisi topik yang tegas dan fokus." fill=#94A3B8 size=20 align=center
}`;

    case 'blank':
    default:
      return `frame "Slide ${numStr}" w=${SLIDE_W} h=${SLIDE_H} fill=${bg} stroke=${cardStroke} stroke_w=1 {
  text "Slide ${numStr}" x=72 y=64 fill=${textMuted} size=18 weight=600
}`;
  }
}

/** 4-Slide Starter Presentation Deck (16:9 Pitch Deck) */
export function buildStarterDeckDsl(): string {
  return [
    buildSlideDsl('title', 1, true),
    buildSlideDsl('two-col', 2, false),
    buildSlideDsl('metrics', 3, false),
    `frame "Slide 04 — Closing" w=${SLIDE_W} h=${SLIDE_H} layout=column padding=96 gap=24 items=center justify=center fill=#11131C stroke=#262A40 stroke_w=1 {
  text "TERIMA KASIH" fill=#0D99FF size=16 weight=700 align=center
  text "Mari Berdiskusi & Mulai Membangun" fill=#FFFFFF size=54 weight=700 align=center
  text "Tekan tombol panah kiri / kanan untuk berpindah slide, atau Esc untuk kembali ke editor." fill=#94A3B8 size=20 align=center
}`
  ].join('\n\n');
}

/**
 * Exports all top-level frames as a standalone, offline-ready Interactive HTML5 Presentation Deck
 * (supports Arrow keys, Space, click navigation, progress bar, and Print-to-PDF 16:9 pages!).
 */
export function buildStandaloneDeckHtml(
  projectName: string,
  fullCanvasSvg: string,
  slides: FrameItemDto[]
): string {
  // Extract inner SVG elements (everything between <svg ...> and </svg>)
  const openEnd = fullCanvasSvg.indexOf('>');
  const closeStart = fullCanvasSvg.lastIndexOf('</svg>');
  const innerSvg =
    openEnd !== -1 && closeStart > openEnd
      ? fullCanvasSvg.slice(openEnd + 1, closeStart)
      : fullCanvasSvg;

  const slidesMarkup = slides
    .map((fr, idx) => {
      const vb = `${fr.x} ${fr.y} ${Math.max(1, fr.w)} ${Math.max(1, fr.h)}`;
      return `<section class="slide${idx === 0 ? ' active' : ''}" data-index="${idx}">
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="${vb}" preserveAspectRatio="xMidYMid meet">
    ${innerSvg}
  </svg>
</section>`;
    })
    .join('\n');

  const safeTitle = projectName.replace(/[<>&"]/g, '');

  return `<!doctype html>
<html lang="id">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>${safeTitle} — Kinetix Presentation</title>
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    html, body { width: 100%; height: 100%; background: #0c0d12; color: #f4f4f5; font-family: Inter, system-ui, sans-serif; overflow: hidden; }
    .deck { position: relative; width: 100vw; height: 100vh; display: grid; place-items: center; }
    .slide { position: absolute; inset: 0; display: none; place-items: center; padding: 24px; }
    .slide.active { display: grid; }
    .slide svg { width: 100%; height: 100%; max-width: 100vw; max-height: 100vh; border-radius: 6px; box-shadow: 0 24px 64px rgba(0,0,0,0.45); background: #ffffff; }
    .hud { position: fixed; bottom: 18px; left: 50%; transform: translateX(-50%); display: flex; align-items: center; gap: 10px; padding: 6px 12px; border-radius: 999px; background: rgba(18, 20, 28, 0.85); border: 1px solid rgba(255,255,255,0.12); backdrop-filter: blur(8px); font-size: 12px; z-index: 10; }
    .hud button { background: transparent; border: 1px solid rgba(255,255,255,0.16); color: #fff; border-radius: 999px; padding: 4px 12px; cursor: pointer; font-size: 12px; }
    .hud button:hover { background: rgba(255,255,255,0.12); }
    .progress { position: fixed; bottom: 0; left: 0; height: 3px; background: #0d99ff; transition: width 0.25s ease; }
    @media print {
      html, body { overflow: visible; background: #fff; }
      .hud, .progress { display: none !important; }
      .deck { display: block; height: auto; }
      .slide { position: static; display: block !important; page-break-after: always; padding: 0; width: 100vw; height: 100vh; }
      .slide svg { box-shadow: none; border-radius: 0; }
    }
  </style>
</head>
<body>
  <main class="deck">${slidesMarkup}</main>
  <div class="hud">
    <button onclick="go(-1)">Prev</button>
    <span id="counter">1 / ${slides.length}</span>
    <button onclick="go(1)">Next</button>
    <button onclick="window.print()">Print / PDF</button>
  </div>
  <div class="progress" id="bar"></div>
  <script>
    const slides = Array.from(document.querySelectorAll('.slide'));
    let cur = 0;
    function show(i) {
      cur = Math.max(0, Math.min(slides.length - 1, i));
      slides.forEach((s, idx) => s.classList.toggle('active', idx === cur));
      document.getElementById('counter').textContent = (cur + 1) + ' / ' + slides.length;
      document.getElementById('bar').style.width = (((cur + 1) / Math.max(1, slides.length)) * 100) + '%';
    }
    function go(d) { show(cur + d); }
    window.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === ' ' || e.key === 'PageDown') { e.preventDefault(); go(1); }
      if (e.key === 'ArrowLeft' || e.key === 'PageUp') { e.preventDefault(); go(-1); }
      if (e.key === 'Home') show(0);
      if (e.key === 'End') show(slides.length - 1);
    });
    show(0);
  </script>
</body>
</html>`;
}
