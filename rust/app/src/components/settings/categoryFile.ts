// Importing a file with categories: what it would add comes first, as a question. For the settings of both layouts.
import { t, tn } from "../../i18n";
import { api, dataGen, type CategoryImport } from "../../lib/api";
import { loadCategories, state, toast } from "../../lib/store";
import { confirm } from "../../lib/ui";

function text(r: CategoryImport): string {
  const items = [r.apps ? tn("common.nApps", r.apps) : "", r.sites ? tn("common.nSites", r.sites) : ""].filter(Boolean);
  return [
    r.categories && tn("set.cats.new", r.categories),
    r.rules && tn("set.cats.rules", r.rules),
    items.length && t("set.cats.sort", { what: items.length > 1 ? t("set.cats.both", { a: items[0], b: items[1] }) : items[0] }),
    r.mappedSites && tn("set.cats.mapped", r.mappedSites),
    r.kept && tn("set.cats.kept", r.kept),
    r.replaced && tn("set.cats.replaced", r.replaced),
    r.skippedRules && tn("set.cats.skipped", r.skippedRules),
  ]
    .filter(Boolean)
    .join("\n");
}
export async function importCategoryFile(path: string) {
  const r = await api.importCategories(path, true);
  if (!(r.categories || r.rules || r.apps || r.sites || r.mappedSites)) return toast(t("set.cats.nothing"));
  if (!(await confirm(t("set.cats.ask"), text(r), { ok: t("common.import") }))) return;
  await api.importCategories(path, false);
  await loadCategories();
  state.tick++;
  dataGen.value++; // the rows of 撤销, and the pages that the 1.x style keeps below the settings
  toast(t("set.cats.imported"));
}
