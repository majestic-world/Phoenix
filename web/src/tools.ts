import powershell from '../../assets/icons/powershell.svg';
import codex from '../../assets/icons/codex.svg';
import claude from '../../assets/icons/claude.svg';
import omp from '../../assets/icons/omp.svg';
import opencode from '../../assets/icons/opencode.svg';
import type { IconName } from './Icon.svelte';

/** What a session can run: its logo and the command behind it. */
export const tools: Record<string, { logo: string; command: string }> = {
  PowerShell: { logo: powershell, command: 'pwsh' },
  Codex: { logo: codex, command: 'codex' },
  'Claude Code': { logo: claude, command: 'claude' },
  'Oh My Pi': { logo: omp, command: 'omp' },
  OpenCode: { logo: opencode, command: 'opencode2' },
};

const kinds: Record<string, IconName> = {
  read: 'file',
  edit: 'pencil',
  move: 'pencil',
  delete: 'trash',
  search: 'search',
  execute: 'terminal',
  think: 'brain',
  fetch: 'globe',
  switch_mode: 'wrench',
  other: 'wrench',
};
const actions: Record<string, string> = {
  read: 'Ler',
  write: 'Escrever',
  edit: 'Editar',
  search: 'Buscar',
  delete: 'Excluir',
  move: 'Mover',
};
// Success is the norm: only work in progress and failures need words.
const states: Record<string, { label: string; open?: boolean; failed?: boolean }> = {
  pending: { label: 'Pendente', open: true },
  in_progress: { label: 'Em andamento', open: true },
  completed: { label: '' },
  failed: { label: 'Falhou', failed: true },
  cancelled: { label: 'Cancelado' },
};

/** The first line of a tool message, `título [tipo] · estado`, as src/chat_view/tools.rs reads it. */
export function toolHeader(line: string) {
  let title = line.trim();
  let icon: IconName = 'wrench';
  const end = title.lastIndexOf(' · ');
  const state = end < 0 ? undefined : states[title.slice(end + 3)];
  if (state) title = title.slice(0, end);
  const kind = title.match(/^(.*) \[(\w+)\]$/);
  if (kind && kinds[kind[2]]) {
    title = kind[1];
    icon = kinds[kind[2]];
  }
  const action = title.match(/^\s*(\w+)\s*:\s*(.*\S)/);
  if (action && actions[action[1]]) title = `${actions[action[1]]} ${action[2]}`;
  return { title, icon, state };
}
