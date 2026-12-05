import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

/** Rust `rule_images::RuleImageView`. path = 복사본 절대 경로, missing = 복사본이 지금 없음. */
export interface RuleImageView {
  id: string;
  path: string;
  missing: boolean;
}

// 변경 명령은 변경 후 전체 목록을 돌려준다. 복사·삭제는 Rust가 한다.
export const getRuleImages = () => invoke<RuleImageView[]>("get_rule_images");
export const addRuleImage = (sourcePath: string) =>
  invoke<RuleImageView[]>("add_rule_image", { sourcePath });
export const replaceRuleImage = (id: string, sourcePath: string) =>
  invoke<RuleImageView[]>("replace_rule_image", { id, sourcePath });
export const deleteRuleImage = (id: string) => invoke<RuleImageView[]>("delete_rule_image", { id });

/** 이미지 파일 하나를 고른다. 취소하면 null. */
export async function pickImage(): Promise<string | null> {
  const r = await open({
    multiple: false,
    filters: [{ name: "이미지", extensions: ["png", "jpg", "jpeg", "webp", "gif"] }],
  });
  return typeof r === "string" ? r : null;
}

/** 복사본 경로 → asset 프로토콜 주소 (scope는 images 폴더만). */
export const imageSrc = (path: string) => convertFileSrc(path);
