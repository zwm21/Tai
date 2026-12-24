<script setup lang="ts">
import { t } from "../../i18n";
</script>

<template>
  <div class="o-empty" :title="t('simple.nothing')">
    <div class="c back"><i class="a" /><i class="b" /></div>
    <div class="c front">
      <i class="a" /><i class="b"><span>Tai</span></i>
      <small>{{ t("simple.noData") }}</small>
    </div>
  </div>
</template>

<style scoped>
.o-empty {
  position: relative;
  flex: none;
  width: 130px;
  height: 130px;
}
.c {
  position: absolute;
  width: 100px;
  height: 100px;
  border: 4px solid transparent;
  border-radius: 12px;
  background: var(--o-bg) padding-box;
  filter: drop-shadow(2px 3.5px 5px rgb(216 210 210 / 0.1));
}
.back {
  left: 15px;
  top: 15px;
  transform: rotate(5deg);
  transform-origin: 0 0;
}
.front {
  left: 30px;
  top: 0;
}
i {
  display: grid;
  place-items: center;
  width: 82px;
  margin: 5px 0 0 5px;
  border-radius: 6px;
  background: #f0f0f0;
  font-style: normal;
}
.a {
  height: 20px;
  background: #c4c4c4;
}
.back .b {
  height: 40px;
}
.front .b {
  height: 30px;
}
span,
small {
  font-size: 10px;
  color: gray;
}
span {
  opacity: 0.4;
}
small {
  display: block;
  margin-top: 5px;
  text-align: center;
  white-space: nowrap;
  opacity: 0.7;
}
</style>
