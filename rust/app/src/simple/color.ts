import { isCustomAccent } from "../lib/store";

/** 主题颜色 (General.ThemeColor, for 极简 only). Its default is the blue of 1.x. The dark theme of 1.x has a lighter one,
 *  which nobody saw there because the default is always in the settings: the blue can hardly be read on the dark ground. */
export const accent = (color: string | undefined, dark: boolean) => (isCustomAccent(color) ? color! : dark ? "#8780f7" : "#2b20d9");
