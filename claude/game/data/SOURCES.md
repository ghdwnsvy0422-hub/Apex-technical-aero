# 자료 출처

| 자료 | 쓰는 곳 | 출처 | 조건 |
|---|---|---|---|
| 도로 중심선, 건물 윤곽, 해안선, 부두, 호수, 숲 | `tracks/`의 `path`, `cities/`, `scenes/`, `landmarks.json` | © OpenStreetMap contributors | [ODbL 1.0](https://www.openstreetmap.org/copyright). 이 자료로 만든 파일을 나눠 줄 때도 같은 조건이 붙는다 |
| 모나코 땅 높이 | `tracks/monaco.json`, `cities/monaco.json` | IGN RGE ALTI | [Licence Ouverte 2.0](https://www.etalab.gouv.fr/licence-ouverte-open-licence/) |
| 나머지 서킷 땅 높이 | `tracks/`의 `path`, 모나코를 뺀 `cities/`, `scenes/` | [Terrain Tiles](https://registry.opendata.aws/terrain-tiles/) (Mapzen 등) | [출처 표시](https://github.com/tilezen/joerd/blob/master/docs/attribution.md) |
| 엔진 소리 | `sound/engine_*.pcm` | [Monza track side](https://freesound.org/people/wandererscapes/sounds/410894/) (wandererscapes, Freesound) | CC0. 녹음 설명에 차종은 없고, 기본음과 통과 속도로 보아 V6 터보 F1로 판단했다 |
| 바닥과 벽 표면, 하늘, 나무 | `assets/cache/surface_*`, `assets/sky*.hdr`, `assets/trees*`, `assets/leaves*` | [Poly Haven](https://polyhaven.com/) | CC0 |
| 사람 몸과 옷, 움직임 | `assets/people/` | [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox) (© 2020 Microsoft Corporation) | [MIT](people_license.txt). 몸을 거리별로 단순하게 줄이고, 갈아입힐 옷 부분을 회색으로 바꾸고, 필요한 동작만 골라 되풀이되게 이었다 |
| 글꼴 | `assets/font_*.ttf` | Rajdhani (© 2014 Indian Type Foundry), Barlow Condensed (© 2017 The Barlow Project Authors), Poppins (© 2020 The Poppins Project Authors), Exo 2 (© 2013 The Exo 2 Project Authors), Montserrat (© 2011 The Montserrat Project Authors) | [SIL Open Font License 1.1](https://openfontlicense.org) |
| 메뉴 한글 글꼴 | `fonts/menu_*.otf` | [Pretendard 1.3.9](https://github.com/orioncactus/pretendard) (길형진) | [SIL OFL 1.1](fonts/OFL.txt). 글자를 2,350자로 줄인 수정본이라 글꼴 안의 이름을 바꿨다 |
| 관중 웅성거림 | `sound/crowd_calm.pcm` | [Crowd and field noise before and during homerun hit at MLB baseball stadium](https://freesound.org/people/bmadore/sounds/691975/) (bmadore, Freesound) | CC0. 앞쪽 0.8~13초만 쓴다 |
| 관중 함성 | `sound/crowd_cheer.pcm` | [MLB Crowd Cheer - 09032022.wav](https://freesound.org/people/tylermyers1992/sounds/649156/) (tylermyers1992, Freesound) | CC0. 8~22초만 쓴다 |
| 휠 건 | `sound/wheel_gun.pcm` | [Air Impact Wrench](https://freesound.org/people/sevenbsb/sounds/349398/) (sevenbsb, Freesound) | CC0. 3.19~3.84초만 쓴다 |
| 배경음악(메뉴, 출발 직전) | `sound/theme.ogg` | [Determined Pursuit](https://opengameart.org/content/determined-pursuit-epic-orchestra-loop) (Emma_MA, OpenGameArt) | CC0. 크기만 맞췄다 |
| 배경음악(결과) | `sound/finish.ogg` | [QaziJamJam](https://opengameart.org/content/qazijamjam-orchestral-battle-theme) (OpenGameArt) | CC0. 끝의 여운을 처음에 겹쳐 이어지게 했다 |
| 오프닝 곡 (aurora_speedway) | `sound/anthems/aurora_speedway.ogg` | [Trap Racing](https://archive.org/details/jamendo-550228) (Sevennotes, Jamendo) | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (melbourne) | `sound/anthems/melbourne.ogg` | [Cyberguitar](https://archive.org/details/jamendo-429123) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (shanghai) | `sound/anthems/shanghai.ogg` | [The Way of the Warrior](https://archive.org/details/jamendo-466340) (MKHLSDRV, Jamendo) | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 서킷마다 해의 위치 | `data/airs.json` | `tools/sun.py`가 2026 그랑프리 날짜와 출발 시각으로 계산. 밤 경기는 낮 시각으로 바꿔 계산 | 직접 계산 |
| 오프닝 곡 (suzuka) | `sound/anthems/suzuka.ogg` | [Japanese Drift](https://archive.org/details/jamendo-337670) (Kozirsky, Jamendo) | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (bahrain) | `sound/anthems/bahrain.ogg` | [Arabic drift](https://archive.org/details/jamendo-467620) (MKHLSDRV, Jamendo) | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (jeddah) | `sound/anthems/jeddah.ogg` | [Paradise Trouble](https://archive.org/details/jamendo-592913) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (miami) | `sound/anthems/miami.ogg` | [Hipster Shake](https://archive.org/details/jamendo-601102) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (montreal) | `sound/anthems/montreal.ogg` | [Get It Started](https://archive.org/details/jamendo-475234) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (monaco) | `sound/anthems/monaco.ogg` | [Head High](https://archive.org/details/jamendo-576215) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (barcelona) | `sound/anthems/barcelona.ogg` | [Shiny New Kicks](https://archive.org/details/jamendo-575432) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (madrid) | `sound/anthems/madrid.ogg` | [Cowbell](https://archive.org/details/jamendo-466417) (MKHLSDRV, Jamendo) | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (spielberg) | `sound/anthems/spielberg.ogg` | [Illusions](https://archive.org/details/jamendo-430496) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (silverstone) | `sound/anthems/silverstone.ogg` | [Pedal To The Metal](https://archive.org/details/jamendo-584226) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (spa) | `sound/anthems/spa.ogg` | [Phonk Trap](https://archive.org/details/jamendo-532221) (V-Sign Beatz, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (budapest) | `sound/anthems/budapest.ogg` | [Black Light](https://archive.org/details/jamendo-569198) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (zandvoort) | `sound/anthems/zandvoort.ogg` | [Drift Line](https://archive.org/details/jamendo-562577) (Papasound, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (monza) | `sound/anthems/monza.ogg` | [Ready For This](https://archive.org/details/jamendo-533300) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (baku) | `sound/anthems/baku.ogg` | [This Is Phonk](https://archive.org/details/jamendo-477813) (MKHLSDRV, Jamendo) | [CC BY-SA 3.0](https://creativecommons.org/licenses/by-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (singapore) | `sound/anthems/singapore.ogg` | [Bangkok Rain](https://archive.org/details/jamendo-558635) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (austin) | `sound/anthems/austin.ogg` | [Grillz & Gold](https://archive.org/details/jamendo-525522) (Moonwalk, Jamendo) | [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (mexico) | `sound/anthems/mexico.ogg` | [Invisible Reflection](https://archive.org/details/jamendo-549765) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (interlagos) | `sound/anthems/interlagos.ogg` | [Agressive Trap](https://archive.org/details/jamendo-395441) (V-Sign Beatz, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (las_vegas) | `sound/anthems/las_vegas.ogg` | [Bring It On](https://archive.org/details/jamendo-599877) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (lusail) | `sound/anthems/lusail.ogg` | [Future Space](https://archive.org/details/jamendo-449676) (Papasound, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 오프닝 곡 (yas_marina) | `sound/anthems/yas_marina.ogg` | [Off The Wall](https://archive.org/details/jamendo-580450) (Infraction, Jamendo) | [CC BY-NC-SA 3.0](https://creativecommons.org/licenses/by-nc-sa/3.0/). 40박자만 잘라 쓰고 크기를 맞췄다. 자른 파일도 같은 조건이다 |
| 버튼 이동음 | `sound/menu_move.pcm` | [UI Keyboard Key Click](https://freesound.org/people/Qvantor/sounds/878241/) (Qvantor, Freesound) | CC0 |
| 값 바꿈음 | `sound/menu_change.pcm` | [the sound of a small switch](https://freesound.org/s/884046/) (KINITØ.dev, Freesound) | CC0 |
| 결정음, 뒤로음 | `sound/menu_accept.pcm`, `sound/menu_back.pcm` | [Column Gear Select Up](https://freesound.org/people/E-Audio/sounds/118243/) (E-Audio), [Button](https://freesound.org/people/willswats/sounds/879509/) (willswats), [Cinematic Woosh SFX-010](https://freesound.org/people/AudioPapkin/sounds/648729/) (AudioPapkin), [Clean fast Swoosh](https://freesound.org/people/Danjocross/sounds/507466/) (Danjocross), 모두 Freesound | CC0. 변속 레버 소리를 바탕으로 겹쳤다 |
| 출발음 | `sound/menu_start.pcm` | 위 엔진 녹음의 17.15~19.25초(차가 지나가는 순간)와 Cinematic Woosh SFX-010 | CC0 |
| 팀 로고 | `assets/logos.png` (저장소에 넣지 않음) | [formula1.com](https://www.formula1.com/en/teams) 팀 소개의 SVG, 주소는 `garages.json` | 각 팀의 상표다. 혼자 쓰는 용도로만 받아 쓰고 나눠 주지 않는다 |

엔진 소리는 `python3 tools/engine_sound.py assets_raw/sound/410894.mp3`로 다시 만든다(녹음 파일은 따로 받아야 한다). 관중과 휠 건은 `assets_raw/sound/번호/번호.mp3`에 받아 두고 `python3 tools/scene_sound.py`로 다시 만든다. 음악과 버튼음은 `assets_raw/music/`, `assets_raw/menu/`에 받아 두고 `python3 tools/menu_sound.py`로 다시 만든다. 출발 신호음, 무전음, 잭과 공기 소리, 차가 가르는 바람 소리는 녹음 없이 프로그램이 만든다.

사람은 Blender 파이썬 모듈(`bpy`)과 Microsoft Rocketbox 저장소를 받아 둔 뒤 `python3 tools/bake_people.py bpy폴더 저장소폴더 작업폴더`로 다시 만든다. 누구를 쓰고 어떤 동작을 하는지는 `people.json`에 있다.

메뉴 글꼴은 `python3 tools/fonts.py`로 다시 만든다.

모나코는 `python3 tools/survey.py monaco`, 나머지는 `python3 tools/circuits.py 이름`으로 다시 만든다. 시가지는 `python3 tools/city.py 이름`, 전원 서킷의 주변은 `python3 tools/scene.py 이름`, 관중석은 `python3 tools/stands.py 이름`으로 만든다. `assets_raw/osm/이름/`에 받아 둔 지도가 있어야 한다.

팀 로고는 `python3 tools/logos.py`로 다시 받는다.

드라이버별 빠르기(`teams.json`의 `rank`)는 [Crash.net의 2026 시즌 최종 순위](https://crash.net/f1/results/1112212/1/formula-1-2026-final-world-championship-standings)를 따랐다.

기울어진 코너의 각도는 잔드보르트 3번 코너 19°·마지막 코너 18°([Formula 1](https://www.formula1.com/en/latest/article/first-look-images-of-zandvoorts-new-banked-corners-revealed.5BXXjRKQadkAX35ZOIWR2F.html), [Motorsport.com](https://au.motorsport.com/f1/news/zandvoort-banked-corner-overtaking/4390069/?nrt=54)), 마드링 라 모누멘탈 24%(약 13.5°)·길이 550 m([Motor Sport](https://www.motorsportmagazine.com/articles/single-seaters/f1/madrings-la-monumental-the-banked-corner-thats-unlike-anything-else-in-f1/)), 제다 13번 코너 12°([Formula 1](https://www.formula1.com/en/latest/article.new-pictures-reveal-jeddahs-sweeping-turn-13-as-construction-continues-ahead.5na8wGmMNk4DDYjMJ5QXV6.html))를 따랐다. 폭 방향 단면은 평평하게 두었다.

`teams.json`의 `style`(직선형, 코너형 따위)은 이 게임을 위해 지어낸 성격이고 실제 팀의 자료가 아니다.
