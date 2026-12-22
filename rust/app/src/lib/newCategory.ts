// 新建分类… from any category picker (#160): opens the one CategoryEditor mounted in App.vue (NewCategoryHost) and
// resolves with the new category's id once it is saved (null when cancelled). The caller then assigns it.
import { reactive } from "vue";

export type NewCategoryKind = "app" | "web";

export const newCategoryReq = reactive<{ kind: NewCategoryKind | null; resolve: ((id: number | null) => void) | null }>({
  kind: null,
  resolve: null,
});

/** Picker entry id for 新建分类… (never a real category id). */
export const NEW_CATEGORY = -1;

export function createCategory(kind: NewCategoryKind): Promise<number | null> {
  newCategoryReq.resolve?.(null); // a request still open (should not happen): cancel it
  return new Promise((resolve) => {
    newCategoryReq.kind = kind;
    newCategoryReq.resolve = resolve;
  });
}

export function finishNewCategory(id: number | null) {
  const r = newCategoryReq.resolve;
  newCategoryReq.kind = null;
  newCategoryReq.resolve = null;
  r?.(id);
}
