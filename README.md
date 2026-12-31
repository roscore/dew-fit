![dew-fit에서 한파 설정을 고정하고 창 종류와 시점을 바꾸는 화면](media/demo.gif)

# dew-fit · 오늘 밤 우리 집 창문에 물 맺힐까?

실내 온습도와 바깥 기온을 넣으면 유리 중앙, 유리 가장자리, 창틀, 벽과 모서리 중 어디가 가장 먼저 젖을지 보여줍니다. 가장 취약한 부위와 당장 바꿔볼 습도 목표 하나를 판정 옆에서 확인하세요.

**정상상태 추정치입니다. 결로·곰팡이 진단이나 시공 판단에 사용하지 마세요.**

## 사용하기

Try it: 배포본은 저장소 **About**의 웹사이트 링크에서 열 수 있습니다(배포가 설정된 경우).

1. 실내 온습도, 바깥 기온, 창·벽 조건을 입력합니다. 서울 1월 평년값과 −12°C 한파는 비교용이며 오늘의 예보는 아닙니다.
2. 방을 드래그해 돌리고, 휠이나 −/+로 확대합니다. 부위에 마우스를 올리면 표면온도와 이슬점이 보입니다. WebGL2를 쓸 수 없으면 2D 단면으로 전환됩니다.
3. **A 고정**으로 기준을 남긴 뒤 입력을 바꾸세요. 고스트 윤곽, 표의 A 온도/현재−A 차이, 그래프의 점선이 기준 시나리오입니다. CSV는 −20~10°C의 정수 단위 스윕을 부위별로 내보냅니다.
4. **링크 공유**는 현재 조건만 주소 해시에 넣습니다. 해시는 서버에 전송되지 않지만 링크를 받은 사람에게는 조건이 보입니다. A는 공유하지 않으며 새로고침 시 초기화됩니다.

## 계산과 대표값

Magnus 식으로 실내 이슬점을 계산합니다(17.62, 243.12°C). 표면온도는 `Ts = Ti − U·Rsi·(Ti−To)`로, 유리·창틀·일반 벽에 `Rsi = 0.13`, 외벽 모서리에 `0.25 m²K/W`를 적용합니다. 가구 뒤처럼 공기 순환이 제한된 곳은 저항이 더 커질 수 있지만 별도로 해석하지 않습니다. 가장자리 `U = min(6.8, Ug + 0.35 + 0.2·Uf)`, 열교 모서리 `U = 1.1·Uwall + 0.16`은 단순 근사입니다. ISO 13788의 표면온도 계수 개념과 연결하면 `fRsi = 1 − U·Rsi`입니다.

| 부위 | 대표 U (W/m²K) | 근거 |
| --- | --- | --- |
| 단창 | 5.7 | AGC Clear Float 제품 예시 |
| 이중창(독립 창 두 겹) | 2.3 | Historic England, *Energy Efficiency and Historic Buildings: Secondary Glazing for Windows*의 약 2.5 및 로이 사용 시 2.0 미만을 참고한 가정 |
| 복층유리 | 2.8 | 일반 공기층 복층유리의 예시: AGC *Glass Configurator*, 4–12–4 맑은 유리 구성 |
| 로이 복층 | 1.1 | Pilkington Optitherm S3 아르곤 충전 복층 예시 |
| 삼중유리 | 0.7 | Glass and Glazing Federation, *Triple Glazing Guidance*, 40 mm 아르곤 + 로이 2면 중앙유리 Ug 예시 |
| 창틀 | 알루미늄 4.5 / PVC 1.4 | 비교용 가정값. 단열바·프로파일 등에 따라 달라짐 |
| 벽 | 없음 1.8 / 보통 0.55 / 좋음 0.23 | 비교용 가정값. 벽체 조립체에 따라 달라짐 |

서울 1월 −1.9°C: 기상청 *한국기후표(1991–2020)*, 서울 108, 1월 평균기온. 제품 인증 U값이 아니며, 샷시 전체와 유리 중앙의 U값을 구분합니다.

표면 RH는 실내 수증기압을 표면 포화수증기압으로 나눈 값입니다. 100% 이상은 응결 가능성을 나타내는 계산값이지 실제 공기의 평형 RH가 아닙니다. `Ts ≤ 이슬점`은 결로 경계, 표면 RH ≥80%는 오래 지속될 경우 곰팡이 위험 신호입니다. RH 경계는 가장 차가운 곳이 표면 RH 100%/80%에 **도달하는 값**으로 실제 목표는 그보다 낮게 잡으세요. 0%에는 유한 이슬점이 없어 여유는 `—`로 표시됩니다. 바람, 누기, 햇빛, 커튼, 습기 이동, 재료 함수율이나 노출 기간은 계산하지 않습니다.

## English

dew-fit estimates which window or wall surface may condense first under a chosen winter scenario. It runs in the browser without sensors, telemetry, or external runtime requests; the CSP allows same-origin loading of the app and its Wasm only.

**Steady-state estimates only; not for diagnosis or construction decisions.**

Try it: use the website link in the repository’s **About** section when a deployment is configured.

Enter indoor temperature and RH, outdoor temperature, glazing, frame, and insulation. Hover over the heatmap to see local surface temperature and dew point. Drag to orbit; use the wheel or buttons to zoom. A section diagram replaces 3D if WebGL2 cannot run. Pin A for a ghost overlay and a baseline/delta column; download the outdoor-temperature sweep as CSV or share the current setup via the URL fragment. Persistent modeled surface RH of 80% or higher flags mold risk; it does not establish mold growth. See the table above for indicative, non-certified U-values and their sources.

## Build · 빌드

Rust (edition 2024), the `wasm32-unknown-unknown` target, Trunk 0.22.2, and Python 3 for the privacy gate. Direct dependencies are pinned; Cargo generates its local lockfile (the registry source URL is not committed).

```sh
cargo generate-lockfile
cargo test --locked
trunk build --release
bash tools/privacy_check.sh --dist
```

Serve `dist` at `/dew-fit/` (or override the base using `--public-url` for a different hosting path). Push CI always builds and checks privacy. Pages steps run on `main` only if `ENABLE_PAGES=true`; enable only after Pages with GitHub Actions is configured and the intended site access is verified. Deploy uses the repository's project subpath. A private repository alone does not guarantee that its Pages site is private.

MIT · [LICENSE](LICENSE)
