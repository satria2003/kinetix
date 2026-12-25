export interface ProjectRecord {
  id: string;
  name: string;
  updatedAt: number;
  nodeCount: number;
  starred: boolean;
  trashed: boolean;
  sceneJson: string;
  thumbnailSvg: string;
}

const STORAGE_KEY = 'simpledesain_projects_v1';

export function generateProjectId(): string {
  return `proj_${Date.now().toString(36)}_${Math.random().toString(36).slice(2, 7)}`;
}

export function loadProjects(): ProjectRecord[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed as ProjectRecord[];
  } catch {
    return [];
  }
}

export function saveProjects(projects: ProjectRecord[]): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(projects));
  } catch {
    // Jika kuota localStorage penuh karena gambar base64 besar, simpan tanpa thumbnail pada proyek lama
    try {
      const compact = projects.map((p, i) =>
        i > 3 ? { ...p, thumbnailSvg: '' } : p
      );
      localStorage.setItem(STORAGE_KEY, JSON.stringify(compact));
    } catch {
      // Ignore storage quota exceeded
    }
  }
}

export function formatRelativeTime(ts: number): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 60) return 'Baru saja';
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins} mnt lalu`;
  const hours = Math.floor(mins / 60);
  if (hours < 24) return `${hours} jam lalu`;
  const days = Math.floor(hours / 24);
  if (days < 30) return `${days} hari lalu`;
  return new Date(ts).toLocaleDateString('id-ID', {
    day: 'numeric',
    month: 'short'
  });
}
