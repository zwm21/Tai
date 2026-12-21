// Filter-rule helpers shared by StringList (chips) and RuleStats (行为 › 规则概况).
// An entry containing regex metacharacters is matched as a regular expression by the tracker.
export type RuleKind = "plain" | "regex" | "bad";

const META = /[\^$.*+?()[\]{}|\\]/;

export function ruleKind(v: string, regex = true): RuleKind {
  if (!regex || !META.test(v)) return "plain";
  try {
    new RegExp(v);
    return "regex";
  } catch {
    return "bad";
  }
}

export function ruleCounts(list: string[], regex = true): { plain: number; regex: number; bad: number; total: number } {
  const c = { plain: 0, regex: 0, bad: 0, total: list.length };
  for (const v of list) c[ruleKind(v, regex)]++;
  return c;
}

/** Data colours of the three kinds (CSS vars, so the random palette re-themes them live). */
export const RULE_COLORS: Record<RuleKind, string> = {
  plain: "var(--chart-1)",
  regex: "var(--chart-3)",
  bad: "var(--destructive)",
};
export const RULE_LABELS: Record<RuleKind, string> = { plain: "普通", regex: "正则", bad: "无效" };
