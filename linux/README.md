# Vido для Linux x86-64

Нативное приложение на Rust для X11 и Wayland. Проверено на Debian 13.

## Установка

В каталоге со скачанным пакетом выполните `sudo apt install ./vido_1.11.2_amd64.deb`. Запустите Vido из меню приложений или командой `vido`. Пакет регистрирует обработчик ссылок vido://. При необходимости выберите его командой `xdg-mime default vido.desktop x-scheme-handler/vido`.

Для запуска без установки распакуйте архив командой `tar -xf vido-linux-x86_64.tar.xz`, затем выполните `./vido-linux-x86_64/vido`. Оставьте yt-dlp и node рядом с программой. Системные зависимости из поля Depends в linux/package.sh понадобятся и для архива.

Видео открываются в mpv. Для обработки файлов нужен FFmpeg, для выбора папки нужен портал рабочего стола. Трей требует поддержки StatusNotifierItem, уведомления требуют службы уведомлений рабочего стола. Vido проверяет релизы linux-vX.Y.Z при запуске и раз в четыре часа. После проверки подписи и SHA-256 новая версия активируется при выходе с пустой очередью или по кнопке «Обновить сейчас». Обновления хранятся в $XDG_DATA_HOME/vido/linux-x64 (обычно ~/.local/share/vido/linux-x64). Права администратора не нужны. Системный пакет остаётся исходной версии. Для возврата к нему закройте Vido и переименуйте файл current в этом каталоге.

## Сборка из корня репозитория

Установите стабильный Rust с Cargo и зависимости пакета, затем выполните

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libssl-dev curl xz-utils desktop-file-utils
bash linux/package.sh
cargo test --locked --release
PATH="$PWD/target/linux-tools/bin:$PATH" python3 linux/fixtures.py
```

Для интеграционных тестов также требуется yt-dlp в PATH. Пакеты и контрольные суммы находятся в target/linux-dist. Для проверки обеих сборок в этом каталоге выполните `sha256sum -c SHA256SUMS-linux.txt`.

Включены [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12) и [Node.js](https://nodejs.org/dist/v22.24.0/). Их лицензии приложены к сборке.
