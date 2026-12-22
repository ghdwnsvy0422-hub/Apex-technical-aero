# 자료 출처

| 자료 | 쓰는 곳 | 출처 | 조건 |
|---|---|---|---|
| 도로 중심선, 건물 윤곽, 해안선, 부두 | `tracks/`의 `path`, `cities/` | © OpenStreetMap contributors | [ODbL 1.0](https://www.openstreetmap.org/copyright). 이 자료로 만든 파일을 나눠 줄 때도 같은 조건이 붙는다 |
| 모나코 땅 높이 | `tracks/monaco.json`, `cities/monaco.json` | IGN RGE ALTI | [Licence Ouverte 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) |
| 나머지 서킷 땅 높이 | `tracks/`의 `path` | [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Mapzen 등) | [출처 표시](https://github.com/tilezen/joerd/blob/master/docs/attribution.md) |
| 엔진 소리 | `sound/engine_*.pcm` | [Monza track side](https://freesound.org/people/wandererscapes/sounds/410894/) (wandererscapes, Freesound) | CC0. 녹음 설명에 차종은 없고, 기본음과 통과 속도로 보아 V6 터보 F1로 판단했다 |

엔진 소리는 `python3 tools/engine_sound.py assets_raw/sound/410894.mp3`로 다시 만든다(녹음 파일은 따로 받아야 한다).

모나코는 `python3 tools/survey.py monaco`, 나머지는 `python3 tools/circuits.py 이름`으로 다시 만든다. `assets_raw/osm/이름/`에 받아 둔 지도가 있어야 한다.
