import test from "node:test";
import assert from "node:assert/strict";
import { minuteToTime, timeToMinute, panelError, displayMode } from "./src/display.ts";
const defaults = () => ({ brightness:100, screen_off:false, schedule:{enabled:true,start_minute:1380,end_minute:480,brightness:25},off_schedule:{enabled:false,start_minute:1380,end_minute:480},refresh_fps:null,adaptive_refresh:true });
test("panel time inputs roundtrip midnight and overnight defaults", () => {
  for (const m of [0,1,480,1380,1439]) assert.equal(timeToMinute(minuteToTime(m)),m);
  assert.equal(minuteToTime(1380),"23:00");assert.equal(minuteToTime(480),"08:00");
  for (const s of ["","24:00","23:60","8:00"]) assert.equal(timeToMinute(s),null);
  assert.equal(minuteToTime(NaN),"");assert.equal(minuteToTime(1440),"");
});
test("overlapping timers are allowed and the screen status gives blackout priority", () => {
  const valid=defaults();valid.off_schedule.enabled=true;
  assert.equal(panelError(valid),"");
  assert.equal(displayMode({schedule_active:true,off_schedule_active:true}),"定时黑屏");
  assert.equal(displayMode({screen_off:true,schedule_active:true,off_schedule_active:true}),"手动黑屏");
  assert.equal(displayMode({schedule_active:true,off_schedule_active:false}),"定时亮度");
  assert.equal(displayMode({}),"常规亮度");
  valid.off_schedule.start_minute=480;
  assert.match(panelError(valid),/黑屏.*不能相同/);
  valid.off_schedule.start_minute=NaN;
  assert.match(panelError(valid),/黑屏开始、结束时间/);
});
test("panel validation accepts project refresh and rejects ambiguous or unsafe settings", () => {
  const valid=defaults();assert.equal(panelError(valid),"");
  valid.schedule.end_minute=valid.schedule.start_minute;assert.match(panelError(valid),/不能相同/);
  valid.schedule.end_minute=480;valid.refresh_fps=31;assert.match(panelError(valid),/1–30/);
  valid.refresh_fps=1;assert.equal(panelError(valid),"");
  valid.schedule.brightness=0;assert.match(panelError(valid),/1–100/);
});
