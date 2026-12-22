# 자료 출처

| 자료 | 쓰는 곳 | 출처 | 조건 |
|---|---|---|---|
| 도로 중심선, 건물 윤곽, 해안선, 부두 | `tracks/`의 `path`, `cities/` | © OpenStreetMap contributors | [ODbL 1.0](https://www.openstreetmap.org/copyright). 이 자료로 만든 파일을 나눠 줄 때도 같은 조건이 붙는다 |
| 모나코 땅 높이 | `tracks/monaco.json`, `cities/monaco.json` | IGN RGE ALTI | [Licence Ouverte 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) |
| 나머지 서킷 땅 높이 | `tracks/`의 `path` | [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Mapzen 등) | [출처 표시](https://github.com/tilezen/joerd/blob/master/docs/attribution.md) |
| 엔진 소리 | `sound/engine_*.pcm` | [Monza track side](https://freesound.org/people/wandererscapes/sounds/410894/) (wandererscapes, Freesound) | CC0. 녹음 설명에 차종은 없고, 기본음과 통과 속도로 보아 V6 터보 F1로 판단했다 |
| 관중 웅성거림 | `sound/crowd_calm.pcm` | [Crowd and field noise before and during homerun hit at MLB baseball stadium](https://freesound.org/people/bmadore/sounds/691975/) (bmadore, Freesound) | CC0. 앞쪽 0.8~13초만 쓴다 |
| 관중 함성 | `sound/crowd_cheer.pcm` | [MLB Crowd Cheer - 09032022.wav](https://freesound.org/people/tylermyers1992/sounds/649156/) (tylermyers1992, Freesound) | CC0. 8~22초만 쓴다 |
| 휠 건 | `sound/wheel_gun.pcm` | [Air Impact Wrench](https://freesound.org/people/sevenbsb/sounds/349398/) (sevenbsb, Freesound) | CC0. 3.19~3.84초만 쓴다 |

엔진 소리는 `python3 tools/engine_sound.py assets_raw/sound/410894.mp3`로 다시 만든다(녹음 파일은 따로 받아야 한다). 관중과 휠 건은 `assets_raw/sound/번호/번호.mp3`에 받아 두고 `python3 tools/scene_sound.py`로 다시 만든다. 출발 신호음, 잭과 공기 소리, 차가 가르는 바람 소리는 녹음 없이 프로그램이 만든다.

모나코는 `python3 tools/survey.py monaco`, 나머지는 `python3 tools/circuits.py 이름`으로 다시 만든다. `assets_raw/osm/이름/`에 받아 둔 지도가 있어야 한다.
