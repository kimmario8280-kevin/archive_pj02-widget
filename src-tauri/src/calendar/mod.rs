//! 4단계 오늘일정: 구글 캘린더 비공개 ICS를 받아 해석·저장·표시한다.
// Task 7에서 명령·스케줄러에 연결될 때까지 쓰는 곳이 테스트뿐이라 경고를 끈다.
#![allow(dead_code)]

pub mod cache;
pub mod fetch;
pub mod parse;
pub mod refresh;
pub mod view;
