import type { AgentOpsPayload, DslExecResult, UiSnapshot } from './types';
import type { RustDesignEngine } from './wasmClient';

export interface CodeTemplate {
  id: string;
  label: string;
  code: string;
}

export const CODE_TEMPLATES: CodeTemplate[] = [
  {
    id: 'login-mobile',
    label: 'Mobile Login (Flat)',
    code: `// Mobile Login Screen — Flat Light
frame "Login Screen" w=375 h=640 fill=#FFFFFF radius=0 stroke=#E5E5E5 stroke_w=1 shadow=false layout=column padding=28 gap=18 {
  column "Header" w=fill gap=6 {
    text "Masuk" size=22 weight=600 fill=#171717
    text "Gunakan akun kerja Anda untuk melanjutkan." size=13 weight=400 fill=#737373
  }

  column "Form" w=fill gap=12 {
    text "Email" size=12 weight=500 fill=#404040
    frame "Email Input" w=fill h=40 fill=#FAFAFA radius=4 stroke=#D4D4D4 stroke_w=1 shadow=false layout=row items=center px=12 {
      text "nama@perusahaan.com" size=13 weight=400 fill=#737373
    }

    text "Kata Sandi" size=12 weight=500 fill=#404040
    frame "Password Input" w=fill h=40 fill=#FAFAFA radius=4 stroke=#D4D4D4 stroke_w=1 shadow=false layout=row items=center px=12 {
      text "••••••••" size=13 weight=400 fill=#737373
    }

    frame "Submit Button" w=fill h=40 fill=#171717 radius=4 shadow=false layout=row items=center justify=center {
      text "Lanjutkan" size=13 weight=500 fill=#FFFFFF align=center
    }
  }

  line "Divider" w=fill stroke=#E5E5E5 stroke_w=1

  row "Alt Auth" w=fill gap=10 {
    frame "Google Btn" w=fill h=38 fill=#FFFFFF radius=4 stroke=#D4D4D4 stroke_w=1 shadow=false layout=row items=center justify=center {
      text "Google" size=12 weight=500 fill=#171717 align=center
    }
    frame "GitHub Btn" w=fill h=38 fill=#FFFFFF radius=4 stroke=#D4D4D4 stroke_w=1 shadow=false layout=row items=center justify=center {
      text "GitHub" size=12 weight=500 fill=#171717 align=center
    }
  }
}`
  },
  {
    id: 'web-dashboard',
    label: 'Web Dashboard (Flat)',
    code: `// Minimalist Flat Web Dashboard (960 x 600)
frame "Web Dashboard" w=960 h=600 fill=#FFFFFF radius=0 stroke=#E5E5E5 stroke_w=1 shadow=false layout=row {
  frame "Sidebar" w=200 h=600 fill=#F7F7F7 radius=0 stroke=#E5E5E5 stroke_w=1 shadow=false layout=column padding=16 gap=8 {
    text "Workspace" size=14 weight=600 fill=#171717
    line "Sep" w=fill stroke=#E5E5E5 stroke_w=1
    rect "Nav Active" w=fill h=32 fill=#EAEAEA radius=4
    rect "Nav Item 2" w=fill h=32 fill=#F7F7F7 radius=4
    rect "Nav Item 3" w=fill h=32 fill=#F7F7F7 radius=4
  }

  column "Main Area" w=fill padding=24 gap=20 {
    row "Topbar" w=fill h=36 items=center justify=between {
      text "Laporan Bulanan" size=18 weight=600 fill=#171717
      frame "Primary Action" w=124 h=34 fill=#171717 radius=4 shadow=false layout=row items=center justify=center {
        text "Buat Baru" size=12 weight=500 fill=#FFFFFF align=center
      }
    }

    row "Metrics" w=fill gap=12 {
      card "Metric 1" w=fill fill=#FAFAFA radius=6 padding=16 gap=6 stroke=#E5E5E5 stroke_w=1 shadow=false {
        text "Pendapatan" size=12 weight=500 fill=#737373
        text "Rp 184,5 Jt" size=20 weight=600 fill=#171717
      }
      card "Metric 2" w=fill fill=#FAFAFA radius=6 padding=16 gap=6 stroke=#E5E5E5 stroke_w=1 shadow=false {
        text "Pengguna Aktif" size=12 weight=500 fill=#737373
        text "42.890" size=20 weight=600 fill=#171717
      }
      card "Metric 3" w=fill fill=#FAFAFA radius=6 padding=16 gap=6 stroke=#E5E5E5 stroke_w=1 shadow=false {
        text "Konversi" size=12 weight=500 fill=#737373
        text "4.2%" size=20 weight=600 fill=#171717
      }
    }

    card "Table Container" w=fill h=340 fill=#FFFFFF radius=6 padding=16 gap=12 stroke=#E5E5E5 stroke_w=1 shadow=false {
      text "Ringkasan Grafik" size=13 weight=600 fill=#171717
      row "Bars" w=fill h=240 items=end gap=14 {
        rect "B1" w=fill h=80 fill=#E5E5E5 radius=2
        rect "B2" w=fill h=120 fill=#E5E5E5 radius=2
        rect "B3" w=fill h=105 fill=#E5E5E5 radius=2
        rect "B4" w=fill h=155 fill=#A3A3A3 radius=2
        rect "B5" w=fill h=180 fill=#525252 radius=2
        rect "B6" w=fill h=215 fill=#171717 radius=2
      }
    }
  }
}`
  },
  {
    id: 'pricing-card',
    label: 'Pricing Card (Flat)',
    code: `// Kartu Harga Datar Minimalis
card "Plan Card" w=320 fill=#FFFFFF radius=6 padding=24 gap=14 stroke=#D4D4D4 stroke_w=1 shadow=false {
  text "PRO PLAN" size=11 weight=600 fill=#737373
  text "Rp 249.000 / bln" size=24 weight=600 fill=#171717
  text "Akses penuh editor & integrasi Agent." size=12 weight=400 fill=#737373

  line "Divider" w=fill stroke=#E5E5E5 stroke_w=1

  text "- Unlimited artboards" size=12 weight=400 fill=#262626
  text "- Declarative DSL & JSON-RPC" size=12 weight=400 fill=#262626
  text "- Export SVG, PNG, JSON" size=12 weight=400 fill=#262626

  frame "CTA" w=fill h=38 fill=#171717 radius=4 shadow=false layout=row items=center justify=center {
    text "Pilih Paket" size=12 weight=500 fill=#FFFFFF align=center
  }
}`
  }
];

export const AGENT_SYSTEM_PROMPT = `You are a UI/UX Design AI Agent controlling **Kinetix** (a Figma-like Rust + WebAssembly + WebGL2 studio).
You can read and create editable vector UI designs using the **Kinetix Declarative DSL** or JSON-RPC batch operations.

## 1. Kinetix DSL Grammar
Elements:
- Containers (can have \`{ ... }\` children & auto-layout):
  - \`frame "Name"\` — Artboard or styled container
  - \`card "Name"\` — Column container with default rounded corners (radius=18)
  - \`row "Name"\` — Transparent horizontal flex container (\`layout=row\`)
  - \`column "Name"\` — Transparent vertical flex container (\`layout=column\`)
- Leaf primitives:
  - \`rect "Name"\` — Rounded/sharp rectangle
  - \`ellipse "Name"\` — Circle or ellipse
  - \`line "Name"\` — Horizontal divider line
  - \`text "Content"\` — Typography node (supports \`\\n\`)

Attributes (\`key=value\`):
- Dimensions: \`w=375\` | \`w=fill\` (stretches inside row/column) | \`w=auto\`, \`h=760\` | \`h=auto\`, optional \`x=...\`, \`y=...\`
- Auto-Layout (on frame/card/row/column): \`layout=column|row|none\`, \`padding=24\` (or \`px=20 py=14\`), \`gap=12\`, \`items=start|center|end\`, \`justify=start|center|end|between\`
- Visuals: \`fill=#0F172A\` | \`fill=none\`, \`fill_a=0.8\`, \`opacity=1.0\`, \`radius=16\`, \`stroke=#334155\`, \`stroke_w=1.5\`, \`shadow=sm|md|lg|true|false\`
- Text: \`size=16\`, \`weight=400|500|600|700\`, \`align=left|center|right\`, \`lh=1.4\`

## 2. Browser / Runtime Agent SDK (\`window.kinetix\`)
- \`window.kinetix.runCode(dslString, 'append' | 'replace')\` -> Compiles DSL into editable canvas nodes.
- \`window.kinetix.toCode(onlySelected?)\` -> Reads current canvas (or selection) as compact DSL code.
- \`window.kinetix.execOps({ ops: [...] })\` -> Atomic batch JSON-RPC (undoable in 1 step):
  - \`{ "op": "dsl", "mode": "append", "code": "..." }\`
  - \`{ "op": "update", "id": 12, "props": { "fill_color": "#10B981", "radius": 20 } }\`
  - \`{ "op": "rename", "id": 12, "name": "Hero CTA" }\`
  - \`{ "op": "delete", "ids": [14, 15] }\`
  - \`{ "op": "zoom_to_fit" }\`
`;

export interface SimpleDesainAgentApi {
  /** Menjalankan kode DSL deklaratif ('append' menambah artboard di samping kanan, 'replace' mengganti kanvas). */
  runCode(code: string, mode?: 'append' | 'replace'): DslExecResult;
  /** Membaca desain di kanvas saat ini menjadi kode DSL ringkas (hemat token untuk konteks LLM). */
  toCode(onlySelected?: boolean): string;
  /** Menjalankan batch operasi JSON-RPC atomik dari AI Agent tool-call. */
  execOps(payload: AgentOpsPayload | string): DslExecResult;
  /** Membaca metadata state editor & node terpilih saat ini. */
  getState(): UiSnapshot;
  /** Mengekspor SVG murni dari kanvas saat ini. */
  exportSvg(): string;
  /** Mendapatkan System Prompt spesifikasi DSL & Tool Schema untuk diberikan ke LLM/Agent. */
  getSystemPrompt(): string;
}

declare global {
  interface Window {
    kinetix?: SimpleDesainAgentApi;
    simpleDesain?: SimpleDesainAgentApi;
  }
}

export function attachGlobalAgentSdk(
  getEngine: () => RustDesignEngine | null,
  onMutated: () => void
): () => void {
  const api: SimpleDesainAgentApi = {
    runCode(code: string, mode: 'append' | 'replace' = 'append'): DslExecResult {
      const eng = getEngine();
      if (!eng) return { ok: false, error: 'Engine belum siap' };
      const res = eng.runDsl(code, mode, false);
      onMutated();
      return res;
    },
    toCode(onlySelected = false): string {
      const eng = getEngine();
      return eng ? eng.exportDsl(onlySelected) : '';
    },
    execOps(payload: AgentOpsPayload | string): DslExecResult {
      const eng = getEngine();
      if (!eng) return { ok: false, error: 'Engine belum siap' };
      const res = eng.execAgentOps(payload);
      onMutated();
      return res;
    },
    getState(): UiSnapshot {
      const eng = getEngine();
      if (!eng) throw new Error('Engine belum siap');
      return eng.takeUiSnapshot();
    },
    exportSvg(): string {
      const eng = getEngine();
      return eng ? eng.exportSvg() : '';
    },
    getSystemPrompt(): string {
      return AGENT_SYSTEM_PROMPT;
    }
  };

  window.kinetix = api;
  window.simpleDesain = api;

  // Event listener opsional agar ekstensi / script eksternal dapat mengirim CustomEvent('kinetix:agent')
  const handleCustomEvent = (ev: Event) => {
    const ce = ev as CustomEvent<AgentOpsPayload>;
    if (ce.detail) {
      api.execOps(ce.detail);
    }
  };
  window.addEventListener('kinetix:agent', handleCustomEvent);
  window.addEventListener('simpledesain:agent', handleCustomEvent);

  return () => {
    window.removeEventListener('kinetix:agent', handleCustomEvent);
    window.removeEventListener('simpledesain:agent', handleCustomEvent);
    if (window.kinetix === api) {
      delete window.kinetix;
    }
    if (window.simpleDesain === api) {
      delete window.simpleDesain;
    }
  };
}
