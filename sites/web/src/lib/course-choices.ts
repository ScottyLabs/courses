export type CourseChoice = { code: string; name: string; department: string };

function normalize(text: string) {
  return text.toLowerCase().normalize("NFKD").replaceAll(/\p{M}/gu, "");
}
function distance(a: string, b: string): number {
  let previous = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 0; i < a.length; i++) {
    const current = [i + 1];
    for (let j = 0; j < b.length; j++) {
      current.push(
        Math.min(current[j] + 1, previous[j + 1] + 1, previous[j] + (a[i] === b[j] ? 0 : 1)),
      );
    }
    previous = current;
  }
  return previous[b.length];
}

/** Exact codes first, then partial names/codes and small spelling mistakes. */
export function matchCourseChoices(
  courses: CourseChoice[],
  query: string,
  limit = 8,
): CourseChoice[] {
  const text = normalize(query.trim());
  if (!text) return [];
  const compact = text.replaceAll(/[\s-]/gu, "");
  const tokens = text.match(/[\p{L}\p{N}]+/gu) ?? [];
  if (tokens.length === 0) return [];
  return courses
    .map((course) => {
      const code = course.code.replaceAll("-", "");
      const name = normalize(course.name);
      let score = 0;
      if (code === compact) score = 1000;
      else if (/^\d+$/u.test(compact) && code.startsWith(compact)) score = 800;
      else if (name.includes(text)) {
        score = 600 + (name.startsWith(text) ? 50 : 0);
      } else {
        const words = `${normalize(course.code)} ${name}`.match(/[\p{L}\p{N}]+/gu) ?? [];
        const matches = tokens.map((token) => {
          if (words.some((word) => word.startsWith(token))) return 100;
          const tolerance = token.length >= 7 ? 2 : token.length >= 4 ? 1 : 0;
          if (!tolerance) return 0;
          return words.some(
            (word) =>
              Math.abs(word.length - token.length) <= tolerance &&
              distance(token, word) <= tolerance,
          )
            ? 30
            : 0;
        });
        if (matches.every(Boolean)) {
          score = matches.reduce<number>((a, b) => a + b, 0) / matches.length;
        }
      }
      return { course, score };
    })
    .filter((item) => item.score > 0)
    .toSorted((a, b) => b.score - a.score || a.course.code.localeCompare(b.course.code))
    .slice(0, limit)
    .map((item) => item.course);
}
