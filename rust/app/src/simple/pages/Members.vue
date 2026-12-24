<script setup lang="ts">
// The apps or websites of a category (Views/CategoryAppListPage, CategoryWebSiteListPage).
import { computed, ref, shallowRef } from "vue";
import { useRouter } from "vue-router";
import { t } from "../../i18n";
import { api, type App, type WebSite } from "../../lib/api";
import { fail } from "../../lib/store";
import { catsOf, latest, onOutside, own, type Kind } from "../data";
import { openMenu } from "../msg";
import { byName } from "../text";
import Btn from "../ui/Btn.vue";
import Choose, { type Choice } from "../ui/Choose.vue";
import Empty from "../ui/Empty.vue";
import Ico from "../ui/Ico.vue";
import Img from "../ui/Img.vue";
import Rows from "../ui/Rows.vue";

const props = defineProps<{ kind: string; id: string }>();
const router = useRouter();
const kind: Kind = props.kind === "site" ? "site" : "app";
const id = Number(props.id);
/** Renamed or removed by 重新整理全部 and 撤销 in the settings, while this page waits below them. */
const cat = computed(() => catsOf(kind).find((c) => c.id === id));

/** With the description, never the alias, as in 1.x. */
interface Member extends Choice { in: boolean; app?: App; site?: WebSite }
const ofApp = (app: App): Member => ({ id: app.id, label: app.description || app.name, icon: app.iconFile, in: app.categoryId === id, app });
const ofSite = (site: WebSite): Member => ({ id: site.id, label: `${site.title} - ${site.domain}`, icon: site.iconFile, in: site.categoryId === id, site });
const members = shallowRef<Member[] | null>(null);
const [read, readAll] = [latest(), latest()];
const load = () =>
  void read(
    async () => (kind === "app" ? (await api.appsByCategory(id)).map(ofApp) : (await api.sitesByCategory(id)).map(ofSite)),
    (l) => (members.value = l),
  );
load();
onOutside(load);

// ---- 选择: its members and what has no category
const choices = shallowRef<Member[]>([]);
const picking = ref(false);
function choose() {
  void readAll(
    async () =>
      (kind === "app" ? (await api.allApps()).filter((a) => a.categoryId === id || !a.categoryId).map(ofApp) : (await api.allSites()).filter((s) => s.categoryId === id || !s.categoryId).map(ofSite)).sort((a, b) =>
        byName(a.app?.description ?? a.site!.title, b.app?.description ?? b.site!.title),
      ),
    (l) => {
      choices.value = l;
      picking.value = true;
    },
  );
}
const SHORT: Record<string, string> = { vscode: "visual studio code", ps: "photoshop" };
function find(c: Choice, key: string) {
  const { app, site } = c as Member;
  if (site) return site.title.includes(key) || site.domain.includes(key);
  const k = SHORT[key] ?? key.toLowerCase();
  return app!.description.toLowerCase().includes(k) || app!.name.toLowerCase().includes(k);
}
async function finish(on: Set<number>) {
  picking.value = false;
  if (!cat.value) return;
  const l = choices.value;
  const [add, out] = [l.filter((m) => !m.in && on.has(m.id)), l.filter((m) => m.in && !on.has(m.id))].map((x) => x.map((m) => m.id));
  try {
    if (add.length) await own(() => api.setCategory(kind, add, id));
    if (out.length) await own(() => api.setCategory(kind, out, 0));
    members.value = l.filter((m) => on.has(m.id));
  } catch (e) {
    fail(e);
    load();
  }
}
const menu = (e: MouseEvent, m: Member) =>
  openMenu(e, [
    {
      label: t("simple.member.remove"),
      run: () => void own(() => api.setCategory(kind, [m.id], 0)).then(() => (members.value = (members.value ?? []).filter((x) => x.id !== m.id)), fail),
    },
  ]);
const count = computed(() => members.value?.length ?? 0);
</script>

<template>
  <div class="o-p o-fill">
    <div class="o-row o-h1 h"><span>{{ t(kind === "app" ? "remind.kind.category" : "remind.kind.siteCategory") }}</span><Ico n="ChevronRightMed" :size="12" class="ar" /><span class="o-one">{{ cat?.name }}</span></div>
    <div class="top">
      <span>{{ t(kind === "app" ? "simple.member.apps" : "simple.member.sites") }}</span>
      <Btn v-if="cat" :width="150" @click="choose">{{ t("simple.choose") }}</Btn>
    </div>
    <Empty v-if="members && !count" class="none" />
    <Rows v-else-if="members" class="all" :items="members" :h="69">
      <template #default="{ it }">
        <div class="mem" role="listitem" data-c="Member" @click="router.push(`/${kind}/${it.id}`)" @contextmenu.stop.prevent="menu($event, it)">
          <Img class="im" :file="it.icon" :size="25" /><span class="o-one">{{ it.label }}</span>
        </div>
      </template>
    </Rows>
    <Choose
      v-if="picking"
      :title="t(kind === 'app' ? 'simple.pick.app' : 'simple.pick.site')"
      :placeholder="t(kind === 'app' ? 'simple.search.app' : 'simple.search')"
      :items="choices"
      :ticked="choices.filter((m) => m.in).map((m) => m.id)"
      :find="find"
      @close="picking = false"
      @done="finish"
    />
  </div>
</template>

<style scoped>
.h {
  margin-bottom: 20px;
}
.ar {
  margin: 0 10px;
  color: #cccccc;
}
.top {
  display: flex;
  justify-content: space-between;
}
.none {
  margin: 20px auto auto;
}
.all {
  margin-top: 20px;
}
.mem {
  display: flex;
  align-items: center;
  height: 59px;
  margin-bottom: 10px;
  padding: 0 15px;
  border: 2px solid transparent;
  border-radius: 11px;
  background: var(--o-bg) padding-box;
  box-shadow: 2px 3.5px 1px rgb(243 243 243 / 0.15);
}
.mem:hover {
  border-color: #2b20d9;
}
.im {
  width: 50px;
  margin-right: 10px;
}
</style>
