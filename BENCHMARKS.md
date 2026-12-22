# 측정 기록

판(이 저장소의 커밋)마다 조건식과 흐름 검사가 얼마나 걸리는지 남긴다. 방법과 판단은 FlowMat [`docs/operations/performance-baseline.md`](https://github.com/Dev-Forge-Regime/FlowMat/blob/main/docs/operations/performance-baseline.md) §8을 따른다. 서버의 정본은 Java다. 이 표는 판 사이의 회귀를 보려는 기록이고, 정본을 바꾸는 근거로 쓰지 않는다.

- **재는 법.** `scripts/bench.sh`를 같은 기계에서 세 번 돌리고, 숫자는 그 범위로 적는다. 릴리스 빌드이고 다른 일을 돌리지 않은 상태에서 잰다.
- **조건식.** `generated.json`의 원문을 모두 컴파일하고, 컴파일된 것을 스냅숏마다 평가한다. 30번 데우고 30번 재어 라운드 중앙값을 원문 하나와 평가 한 번으로 나눈다.
- **흐름 검사.** `validation.json`의 그래프를 모두 읽어 두고 `validate()`만 잰다. 20번 데우고 30번 재며, 검사 한 번마다 따로 잰다. 값은 중앙값과 p95(가까운 순위)다. FlowMat의 `FlowKernelChicoryBenchmarkTest`가 Java `check()`를 재는 방식과 같다.
- **비교.** 같은 기계의 줄끼리만 비교한다. 기계가 바뀌면 바로 앞 판도 새 기계에서 다시 재어 함께 적는다.
- **열의 뜻.** compute는 잰 커밋이다. 그 커밋 위에 아직 커밋하지 않은 측정 코드나 고정 입력이 있으면 `+changes`를 붙이고, 그 내용을 메모에 적는다. 고정 입력은 `FIXTURES_SOURCE`의 FlowMat 커밋이다.

| 날짜 | compute | 고정 입력 | 조건식 컴파일 ns/원문 | 조건식 평가 ns/번 | 흐름 검사 중앙값 µs | 흐름 검사 p95 µs | 기계 | rustc | 메모 |
|---|---|---|---|---|---|---|---|---|---|
| 2026-12-17 | `b8415f9+changes` | `c84e550` | 1,472–1,480 | 40.4–40.9 | 105.9–107.6 | 192.2–196.4 | Intel(R) Xeon(R) Processor @ 2.10GHz, 4 cores, Linux 6.18.44-fc-v2836 | 1.97.0 | 첫 줄. 크레이트 소스는 `b8415f9` 그대로이고, 측정 코드(`examples/bench.rs`, `scripts/bench.sh`)만 더한 상태. 그래프 176개, 검사 5,280번 |
| 2026-12-22 | `2e0aed8` | `ef13c3d` | 1,179–1,459 | 32.6–40.1 | 98.7–100.8 | 176.3–181.3 | Intel(R) Xeon(R) Processor @ 2.10GHz, 4 cores, Linux 6.18.44-fc-v4990 | 1.97.0 | 기계가 바뀌어 바로 앞 판을 다시 잰 것. 그래프 181개, 검사 5,430번 |
| 2026-12-22 | `2e0aed8+changes` | `ef13c3d` | 1,190–1,439 | 33.1–40.2 | 95.4–100.2 | 173.1–178.7 | Intel(R) Xeon(R) Processor @ 2.10GHz, 4 cores, Linux 6.18.44-fc-v4990 | 1.97.0 | 아주 큰 지수, 긴 게이트웨이 줄, 큰 지연에서 멈추던 것을 고친 상태. 앞 줄과 번갈아 쟀고 차이는 재는 폭 안이다 |
| 2026-12-22 | `8ddbdd5` | `ef13c3d` | 1,124–1,439 | 31.2–40.3 | 90.6–102.3 | 163.2–188.2 | Intel(R) Xeon(R) Processor @ 2.10GHz, 4 cores, Linux 6.18.44-fc-v4990 | 1.97.0 | 바로 앞 판. 그래프 181개, 검사 5,430번 |
| 2026-12-22 | `8ddbdd5+changes` | `b296c9a` | 1,407–1,439 | 39.2–39.9 | 92.2–94.5 | 170.6–172.3 | Intel(R) Xeon(R) Processor @ 2.10GHz, 4 cores, Linux 6.18.44-fc-v4990 | 1.97.0 | ADR-086의 고리 한도와 `EXTERNAL_ON_LOOP`. 앞 줄과 번갈아 쟀다. 고정 입력이 늘어(그래프 190개, 검사 5,700번) 흐름 검사는 앞 줄과 그대로 비교되지 않는다 |
