export function minuteToTime(minute: number): string {
  if (!Number.isInteger(minute) || minute < 0 || minute >= 1440) return "";
  return `${String(Math.floor(minute / 60)).padStart(2, "0")}:${String(minute % 60).padStart(2, "0")}`;
}
export function timeToMinute(time: string): number | null {
  if (!/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(time)) return null;
  const [hour, minute] = time.split(":").map(Number);
  return hour * 60 + minute;
}
export function panelError(value: any): string {
  if (
    !Number.isInteger(value.brightness) ||
    value.brightness < 1 ||
    value.brightness > 100
  )
    return "常规亮度范围为 1–100%";
  if (
    !minuteToTime(value.schedule.start_minute) ||
    !minuteToTime(value.schedule.end_minute)
  )
    return "请选择有效的开始、结束时间";
  if (value.schedule.start_minute === value.schedule.end_minute)
    return "开始时间与结束时间不能相同";
  if (
    !minuteToTime(value.off_schedule.start_minute) ||
    !minuteToTime(value.off_schedule.end_minute)
  )
    return "请选择有效的黑屏开始、结束时间";
  if (value.off_schedule.start_minute === value.off_schedule.end_minute)
    return "黑屏开始时间与结束时间不能相同";
  if (
    !Number.isInteger(value.schedule.brightness) ||
    value.schedule.brightness < 1 ||
    value.schedule.brightness > 100
  )
    return "定时亮度范围为 1–100%";
  if (
    value.refresh_fps !== null &&
    (!Number.isInteger(value.refresh_fps) ||
      value.refresh_fps < 1 ||
      value.refresh_fps > 30)
  )
    return "刷新频率范围为 1–30 FPS";
  return "";
}
export function displayMode(display: any): string {
  if (display?.screen_off) return "手动黑屏";
  if (display?.off_schedule_active) return "定时黑屏";
  if (display?.schedule_active) return "定时亮度";
  return "常规亮度";
}
