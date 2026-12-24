// What Tai records only after the user was told. One notice for everything that is new, so a new user reads one message.
import type { Config } from "./api";

export type NoticeTopic = "titles" | "timeline";

/** Switched on, and nobody told the user yet. */
export function untold(b: Config["Behavior"]): NoticeTopic[] {
  const out: NoticeTopic[] = [];
  if (b.IsWindowTitleEnabled && !b.IsTitleNoticeShown) out.push("titles");
  if (b.IsTimelineEnabled && !b.IsTimelineNoticeShown) out.push("timeline");
  return out;
}

/** The text, and the row of the settings its button leads to. */
export function notice(topics: NoticeTopic[]) {
  return { text: `notice.${topics.join("_")}` as "notice.titles" | "notice.timeline" | "notice.titles_timeline", hash: `#${topics[0]}` };
}
