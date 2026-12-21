<p align="center">
  <img src="docs/media/icon.png" width="128" height="128" alt="mad installer">
</p>

<h1 align="center">mad installer</h1>

<p align="center">
  ставит клиент <a href="https://github.com/madgram/mad-iOS">mad</a> на айфон в пару кликов, прямо с мака или винды
</p>

<p align="center">
  <a href="https://github.com/madgram/mad-installer/releases/latest/download/mad-installer-macos.dmg"><b>скачать для macOS</b></a>
  ·
  <a href="https://github.com/madgram/mad-installer/releases/latest/download/mad-installer-windows.exe"><b>скачать для Windows</b></a>
  ·
  <a href="#как-пользоваться">как пользоваться</a>
  ·
  <a href="https://t.me/+l-wwJloXQ802ZDcy">канал mad</a>
</p>

<p align="center">
  <a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/madgram/mad-installer?label=%D0%B2%D0%B5%D1%80%D1%81%D0%B8%D1%8F&color=111111&labelColor=2b2b2e" alt="версия"></a>
  <a href="../../releases"><img src="https://img.shields.io/github/downloads/madgram/mad-installer/total?label=%D1%81%D0%BA%D0%B0%D1%87%D0%B8%D0%B2%D0%B0%D0%BD%D0%B8%D0%B9&color=111111&labelColor=2b2b2e" alt="скачиваний"></a>
  <img src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows-111111?labelColor=2b2b2e" alt="macOS и Windows">
</p>

<p align="center">
  <a href="https://github.com/madgram/mad-installer/raw/main/docs/media/promo.mp4">
    <img src="docs/media/preview.gif" width="760" alt="как работает mad installer">
  </a>
  <br>
  <sub><a href="https://github.com/madgram/mad-installer/raw/main/docs/media/promo.mp4">смотреть видео со звуком</a></sub>
</p>

---

клиента нет в App Store, поэтому его ставят сайдлоадом: подписывают своим Apple ID и заливают на телефон. обычно для этого нужны Sideloadly, AltStore или терминал. mad installer делает всё сам: подключаешь айфон кабелем, входишь в бесплатный Apple ID, жмёшь «установить». программа скачает свежий релиз, подпишет его и поставит на телефон, а через 7 дней продлит подпись одной кнопкой.

<details>
<summary>скриншоты</summary>
<p align="center">
  <img src="docs/screenshots/home.jpg" width="49%" alt="главный экран">
  <img src="docs/screenshots/login.jpg" width="49%" alt="вход в Apple ID">
  <img src="docs/screenshots/installing.jpg" width="49%" alt="установка">
  <img src="docs/screenshots/done.jpg" width="49%" alt="готово">
</p>
</details>

## как пользоваться

1. скачай установщик из [релизов](../../releases/latest): `.dmg` для мака, `.exe` для винды
2. на винде поставь [Apple Devices](https://apps.microsoft.com/detail/9NP83LWLPZ9K) из Microsoft Store, без него винда не видит айфон
3. подключи айфон кабелем, разблокируй и нажми «доверять»
4. войди в Apple ID и нажми «установить». если mad уже стоит (например, через Sideloadly), войди тем же Apple ID: установщик обновит его поверх, переписки останутся
5. на айфоне: настройки → конфиденциальность и безопасность → режим разработчика, потом настройки → основные → VPN и управление устройством → твой Apple ID → доверять

установщик обновляется сам: когда выходит новая версия, справа вверху появляется кнопка «обновить».

## первый запуск

установщик не подписан сертификатом Apple или Microsoft, поэтому система в первый раз переспросит:

- **мак**: открой dmg и перетащи mad installer в «программы». при первом запуске нажми на него правой кнопкой → «открыть» → «открыть». если мак всё равно не пускает: системные настройки → конфиденциальность и безопасность → внизу «всё равно открыть»
- **винда**: если вылезет синее окно SmartScreen, нажми «подробнее» → «выполнить в любом случае»

## если айфон не находится

- **винда пишет «нужна программа Apple Devices»**: поставь её из Microsoft Store, открой один раз, подожди минуту и переподключи кабель
- **винда пишет «нужен драйвер Apple»**: нажми «поставить» в этой же строке. винда спросит права администратора, установщик сам найдёт драйвер Apple в Windows Update и поставит его. потом переподключи кабель, а если айфон так и не появится, перезагрузи комп
- **«айфон не отвечает»**: переподключи кабель напрямую в компьютер, без хабов, и закрой «Устройства Apple», пока ставишь mad

## ограничения бесплатного Apple ID

- подпись живёт 7 дней, потом нажми «продлить подпись»
- одновременно до 3 приложений с одного Apple ID
- до 10 App ID в неделю, mad занимает 2 (приложение и расширение «поделиться»)

## что с данными

- пароль уходит только в Apple (по протоколу SRP, в открытом виде не передаётся) и нигде не сохраняется
- после входа токен сессии и ключ сертификата лежат в системной связке ключей (Keychain на маке, Credential Manager на винде)
- служебные заголовки входа (anisette) берутся с публичных серверов `new.ani.sidestore.io`, `ani.iloader.app` и `mac-ani.jkcoxson.com` (если один лежит, берётся следующий), пароль и почта туда не попадают
- ipa качается прямо с GitHub-релизов `madgram/mad-iOS` и сверяется по sha256, который отдаёт GitHub
- обновления установщика подписаны отдельным ключом, приложение ставит только то, что подписано им

## сборка

нужны [Rust](https://rustup.rs) и [Bun](https://bun.sh).

```sh
bun install
bun run tauri dev
bun run tauri build
```

сборки для Windows и macOS собирает GitHub Actions (`.github/workflows/build.yml`) на каждый тег `v*` и прикрепляет их к релизу.

## спасибо

- [isideload](https://github.com/nab138/isideload) от nab138 (MIT): вход в Apple ID, сертификаты, подпись
- [idevice](https://github.com/jkcoxson/idevice) от jkcoxson (MIT): общение с айфоном
- [iloader](https://github.com/nab138/iloader) от nab138 (MIT)
- [apple-codesign-quick](https://github.com/Dadoum/apple-codesign-quick) и [Sideloader](https://github.com/Dadoum/Sideloader) от Dadoum
- эмодзи: Apple Color Emoji из [emoji-datasource-apple](https://github.com/iamcal/emoji-data)
- шрифт: SF Pro © Apple
- мокапы: [shots.so](https://shots.so)

mad installer не связан с Apple. лицензия MIT.
