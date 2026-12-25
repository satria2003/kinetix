export type ToolType =
  | 'select'
  | 'hand'
  | 'frame'
  | 'rectangle'
  | 'ellipse'
  | 'line'
  | 'text';

export type NodeKind = 'frame' | 'rectangle' | 'ellipse' | 'line' | 'text' | 'image';
export type TextAlign = 'left' | 'center' | 'right';

export interface ColorDto {
  r: number;
  g: number;
  b: number;
  a: number;
  hex: string;
}

export interface NodeDto {
  id: number;
  name: string;
  kind: NodeKind;
  parent: number | null;
  children: number[];
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: number;
  corner_radius: number;
  opacity: number;
  visible: boolean;
  locked: boolean;
  fill: {
    enabled: boolean;
    color: ColorDto;
  };
  stroke: {
    enabled: boolean;
    width: number;
    color: ColorDto;
  };
  shadow: {
    enabled: boolean;
    offset_x: number;
    offset_y: number;
    blur: number;
    color: ColorDto;
  };
  text: {
    content: string;
    font_size: number;
    font_weight: number;
    align: TextAlign;
    line_height: number;
  } | null;
  image_src: string | null;
  link_to: number | null;
}

export interface LayerItemDto {
  id: number;
  name: string;
  kind: NodeKind;
  depth: number;
  visible: boolean;
  locked: boolean;
  selected: boolean;
  child_count: number;
  collapsed: boolean;
}

export interface EditingTextDto {
  id: number;
  screen_x: number;
  screen_y: number;
  screen_w: number;
  screen_h: number;
  font_size_px: number;
  font_weight: number;
  line_height: number;
  color_hex: string;
  align: TextAlign;
  content: string;
}

export interface UiSnapshot {
  project_name: string;
  active_tool: ToolType;
  zoom: number;
  pan_x: number;
  pan_y: number;
  can_undo: boolean;
  can_redo: boolean;
  total_nodes: number;
  layer_count: number;
  layers_version: number;
  selected_count: number;
  primary_selected: NodeDto | null;
  editing_text: EditingTextDto | null;
}

export interface TextRenderCmd {
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  size: number;
  weight: number;
  lh: number;
  align: TextAlign;
  r: number;
  g: number;
  b: number;
  a: number;
  label: boolean;
  text: string;
}

export interface ImageRenderCmd {
  x: number;
  y: number;
  w: number;
  h: number;
  rot: number;
  r: number;
  op: number;
  ell?: boolean;
  src: string;
}

export interface FrameItemDto {
  id: number;
  name: string;
  w: number;
  h: number;
  fill_hex: string;
}

export interface ProtoLinkDto {
  source_id: number;
  target_id: number;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  selected: boolean;
}

export interface HotspotRectDto {
  id: number;
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface DslExecResult {
  ok: boolean;
  created_ids?: number[];
  total_nodes?: number;
  error?: string;
}

export type AgentOperation =
  | { op: 'dsl'; code: string; mode?: 'append' | 'replace' }
  | { op: 'update'; id: number; props: Record<string, string | number | boolean> }
  | { op: 'rename'; id: number; name: string }
  | { op: 'delete'; ids: number[] }
  | { op: 'select'; ids: number[] }
  | { op: 'clear' }
  | { op: 'zoom_to_fit' };

export interface AgentOpsPayload {
  ops: AgentOperation[];
}
