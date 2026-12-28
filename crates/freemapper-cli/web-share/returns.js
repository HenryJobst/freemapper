// One return as a list item: its time and a line per file. The server words the lines.

export function returnItem(entry) {
  const item = document.createElement("li");
  const time = document.createElement("span");
  time.className = "time";
  time.textContent = entry.time;
  const lines = document.createElement("ul");
  for (const text of entry.lines) {
    const line = document.createElement("li");
    line.textContent = text;
    lines.append(line);
  }
  item.append(time, lines);
  return item;
}
