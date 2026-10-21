// Les snippets FTS5 marquent les correspondances entre \u0001 et \u0002.
export interface Segment { text: string; match: boolean }

export function parseSnippet(s: string): Segment[] {
  const out: Segment[] = [];
  let match = false;
  for (const part of s.split(/([\u0001\u0002])/)) {
    if (part === "\u0001") match = true;
    else if (part === "\u0002") match = false;
    else if (part) out.push({ text: part, match });
  }
  return out;
}
