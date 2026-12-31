import type { ReactNode } from "react";

type Block =
  | { kind: "heading"; level: number; text: string }
  | { kind: "list"; ordered: boolean; items: string[] }
  | { kind: "quote"; lines: string[] }
  | { kind: "table"; rows: string[][] }
  | { kind: "rule" }
  | { kind: "line"; text: string };

const heading = /^(#{1,6})\s+(\S.*)$/;
const boldLine = /^\*\*([^*]+)\*\*\s*$/;
const item = /^\s*(?:([-*+•])|\d{1,3}[.)])\s+(.+)$/;
const continued = /^\s{2,}(\S.*)$/;
const rule = /^\s*([-*_])(?:\s*\1){2,}\s*$/;
const separator = /^\|?[\s:|-]+$/;
const inline = /\*\*(.{1,999}?)\*\*|`([^`]{1,999})`|\[([^\]]{1,999})\]\(([^)\s]{1,999})\)|\*([^*\s][^*]{0,999})\*|\\([\\`*_{}[\]()#+.!|<>@&~-])/;
const linked = /^(?:https?|mailto):/i;

function blocks(markdown: string): Block[] {
  const found: Block[] = [];
  let open: Block | undefined;
  for (const line of markdown.split(/\r?\n/)) {
    const [, marks, title] = heading.exec(line) ?? [];
    const [, job] = boldLine.exec(line) ?? [];
    const [, bullet, point] = item.exec(line) ?? [];
    const [, more] = continued.exec(line) ?? [];
    let next: Block;
    if (line.trim() === "") {
      open = undefined;
      continue;
    } else if (marks !== undefined && title !== undefined) {
      next = { kind: "heading", level: marks.length, text: title };
    } else if (job !== undefined) {
      next = { kind: "heading", level: 3, text: job };
    } else if (rule.test(line)) {
      next = { kind: "rule" };
    } else if (point !== undefined) {
      if (open?.kind === "list" && open.ordered === (bullet === undefined)) {
        open.items.push(point);
        continue;
      }
      next = { kind: "list", ordered: bullet === undefined, items: [point] };
    } else if (more !== undefined && open?.kind === "list") {
      open.items.push(`${open.items.pop() ?? ""} ${more}`);
      continue;
    } else if (line.startsWith(">")) {
      const quoted = line.replace(/^>\s?/, "");
      if (open?.kind === "quote") {
        open.lines.push(quoted);
        continue;
      }
      next = { kind: "quote", lines: [quoted] };
    } else if (line.startsWith("|")) {
      const cells = line.replace(/^\||\|\s*$/g, "").split("|").map((cell) => cell.trim());
      if (open?.kind === "table") {
        if (!separator.test(line)) open.rows.push(cells);
        continue;
      }
      next = { kind: "table", rows: [cells] };
    } else {
      next = { kind: "line", text: line.trim() };
    }
    found.push(next);
    open = next;
  }
  return found;
}

function styled(match: RegExpExecArray, key: number): ReactNode {
  const [whole, bold, code, label, target, italic, escaped] = match;
  if (bold !== undefined) return <strong key={key}>{words(bold)}</strong>;
  if (code !== undefined) return <code key={key}>{code}</code>;
  if (italic !== undefined) return <em key={key}>{words(italic)}</em>;
  if (label !== undefined && target !== undefined && linked.test(target)) {
    return (
      <a key={key} href={target} className="text-accText underline">
        {words(label)}
      </a>
    );
  }
  return escaped ?? whole;
}

function words(text: string): ReactNode[] {
  const drawn: ReactNode[] = [];
  let rest = text;
  for (let match = inline.exec(rest); match !== null; match = inline.exec(rest)) {
    drawn.push(rest.slice(0, match.index), styled(match, drawn.length));
    rest = rest.slice(match.index + match[0].length);
  }
  return [...drawn, rest];
}

function draw(block: Block, key: number): ReactNode {
  switch (block.kind) {
    case "heading":
      if (block.level === 1) return <h2 key={key} className="text-23 leading-normal font-extrabold tracking-name">{words(block.text)}</h2>;
      if (block.level === 2) return <h3 key={key} className="mt-3 border-t border-line pt-3 text-12 leading-normal font-extrabold tracking-paper text-ink3 uppercase">{words(block.text)}</h3>;
      return <h4 key={key} className="mt-1.5 text-14.5 leading-normal font-bold">{words(block.text)}</h4>;
    case "list": {
      const List = block.ordered ? "ol" : "ul";
      return (
        <List key={key} className={`ms-4 flex flex-col gap-1 ${block.ordered ? "list-decimal" : "list-disc"} marker:text-ink3`}>
          {block.items.map((text, index) => (
            <li key={index}>{words(text)}</li>
          ))}
        </List>
      );
    }
    case "quote":
      return (
        <blockquote key={key} className="border-s-2 border-line ps-3">
          {block.lines.map((text, index) => (
            <p key={index}>{words(text)}</p>
          ))}
        </blockquote>
      );
    case "table":
      return (
        <table key={key} className="w-full text-start">
          <tbody>
            {block.rows.map((cells, index) => (
              <tr key={index} className="border-b border-line">
                {cells.map((cell, column) => (
                  <td key={column} className="py-1 pe-3 align-top">{words(cell)}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      );
    case "rule":
      return <hr key={key} className="border-line" />;
    case "line":
      return <p key={key}>{words(block.text)}</p>;
  }
}

/** Draws a resume's markdown as a page. A link is a link only for http, https and mailto. Everything else the page can't draw stays text. */
export function Markdown({ text }: { text: string }) {
  return <>{blocks(text).map(draw)}</>;
}
