# Vido для Linux x86-64

Нативное приложение на Rust для X11 и Wayland. Проверено на Debian 13.

## AppImage

Скачайте [Vido-x86_64.AppImage](https://github.com/canek565/vido/releases/download/linux-v1.11.4/Vido-x86_64.AppImage) и [контрольную сумму](https://github.com/canek565/vido/releases/download/linux-v1.11.4/Vido-x86_64.AppImage.sha256) в одну папку. Выполните в ней

```sh
sha256sum -c Vido-x86_64.AppImage.sha256 && chmod +x Vido-x86_64.AppImage
./Vido-x86_64.AppImage
```

Если FUSE недоступен, используйте `./Vido-x86_64.AppImage --appimage-extract-and-run`. Внутри есть Node.js и yt-dlp. Для обработки файлов установите FFmpeg, для воспроизведения mpv. Необходимы системные библиотеки рабочего стола, tar и xz.

## CachyOS и Arch · рецепт AUR

Имя пакета — `vido-canek565-bin`. Установить его можно из репозитория исходников Vido даже до публикации в AUR. Установите git и base-devel, прочитайте [PKGBUILD](aur/PKGBUILD) перед запуском сборки от обычного пользователя.

```sh
git clone --depth 1 https://github.com/canek565/vido.git vido-source
cd vido-source/linux/aur
makepkg -si
vido-canek565
```

После публикации в AUR станет доступна команда `paru -S vido-canek565-bin`. Пакет `vido` в AUR принадлежит другому проекту. Не устанавливайте несколько вариантов Vido одновременно.

**Обновления AppImage и vido-canek565-bin.** Встроенная проверка при запуске и каждые четыре часа. Новая версия после проверки подписи устанавливается при выходе с пустой очередью в каталог пользователя. При следующем запуске исходный файл открывает новую версию. Версия пакета pacman и файл AppImage при этом не меняются. Рецепт AUR обновляется отдельно, для обновления пакета используйте `paru -Syu` после публикации. Для обновлений только через системный менеджер выберите репозиторий pacman ниже.

## Установка и обновления из репозиториев Vido

Выберите один способ. Это собственные репозитории canek565 для x86-64. Подключение выполняется один раз. Установками из репозиториев управляет пакетный менеджер. Встроенное обновление остаётся у переносимой версии и отдельного DEB из Releases.

Отпечаток ключа пакетов — `31746A93D52EBC685753755C153DF65B8C42C0B6`. Перед добавлением ключа проверьте его командой `gpg --show-keys --fingerprint vido.gpg`.

### Flatpak

При установленном Flatpak достаточно одной команды. Подтвердите добавление источника Vido и при необходимости Flathub для среды Freedesktop. Сам Vido распространяется из собственного подписанного репозитория.

```sh
flatpak install --user --from https://raw.githubusercontent.com/canek565/vido/main/Vido.flatpakref
```

Можно также [скачать Vido.flatpakref](https://github.com/canek565/vido/releases/download/linux-v1.11.4/Vido.flatpakref) и открыть в магазине приложений с поддержкой Flatpak. После установки найдите Vido в меню приложений или запустите из терминала.

```sh
flatpak run io.github.canek565.Vido
```

Обновление — `flatpak update --user io.github.canek565.Vido`. В песочнице доступны Загрузки и Видео. Файлы открываются системным проигрывателем через портал.

### APT · Debian / Ubuntu

```sh
base=https://raw.githubusercontent.com/canek565/vido/packages
curl -fsSL "$base/vido.gpg" -o vido.gpg
gpg --show-keys --fingerprint vido.gpg
sudo install -Dm644 vido.gpg /etc/apt/keyrings/vido.gpg
echo "deb [arch=amd64 signed-by=/etc/apt/keyrings/vido.gpg] $base/apt/ ./" | sudo tee /etc/apt/sources.list.d/vido.list
sudo apt update
sudo apt install vido
```

Обновление — `sudo apt update && sudo apt install --only-upgrade vido`.

### pacman · CachyOS и Arch Linux

Если Vido уже установлен через Flatpak, обновляйте его командой `flatpak update --user io.github.canek565.Vido`. Для нативной установки через pacman подключите источник один раз. Если раздел `[vido]` уже есть в /etc/pacman.conf, сразу выполните `sudo pacman -Syu vido`.

```sh
base=https://raw.githubusercontent.com/canek565/vido/packages
curl -fsSL "$base/vido.gpg" -o vido.gpg
gpg --show-keys --fingerprint vido.gpg
sudo pacman-key --add vido.gpg
sudo pacman-key --lsign-key 31746A93D52EBC685753755C153DF65B8C42C0B6
printf '\n[vido]\nSigLevel = Required\nServer = %s/arch\n' "$base" | sudo tee -a /etc/pacman.conf
sudo pacman -Syu
sudo pacman -S vido
```

Дальнейшие обновления — `sudo pacman -Syu`.

### RPM · DNF / Zypper

Потребуются доступные в вашем дистрибутиве FFmpeg и mpv. Проверьте отпечаток при импорте ключа.

```sh
curl -fsSL https://raw.githubusercontent.com/canek565/vido/packages/vido.repo -o vido.repo
sudo install -Dm644 vido.repo /etc/yum.repos.d/vido.repo
sudo dnf install vido
```

Обновление — `sudo dnf upgrade vido`. Для Zypper установите тот же файл в `/etc/zypp/repos.d/vido.repo`, затем используйте `sudo zypper refresh && sudo zypper install vido` и `sudo zypper update vido`.

## Установка вручную

В каталоге со скачанным пакетом выполните `sudo apt install ./vido_1.11.4_amd64.deb`. Запустите Vido из меню приложений или командой `vido`. Пакет регистрирует обработчик ссылок vido://. При необходимости выберите его командой `xdg-mime default vido.desktop x-scheme-handler/vido`.

Для запуска без установки распакуйте архив командой `tar -xf vido-linux-x86_64.tar.xz`, затем выполните `./vido-linux-x86_64/vido`. Оставьте yt-dlp и node рядом с программой. Системные зависимости из поля Depends в linux/package.sh понадобятся и для архива.

Видео открываются в mpv. Для обработки файлов нужен FFmpeg, для выбора папки нужен портал рабочего стола. Трей требует поддержки StatusNotifierItem, уведомления требуют службы уведомлений рабочего стола. Vido проверяет релизы linux-vX.Y.Z при запуске и раз в четыре часа. После проверки подписи и SHA-256 новая версия активируется при выходе с пустой очередью или по кнопке «Обновить сейчас». Обновления хранятся в $XDG_DATA_HOME/vido/linux-x64 (обычно ~/.local/share/vido/linux-x64). Права администратора не нужны. Системный пакет остаётся исходной версии. Для возврата к нему закройте Vido и переименуйте файл current в этом каталоге.

## Сборка из корня репозитория

Установите стабильный Rust с Cargo и зависимости пакета, затем выполните

```sh
sudo apt install build-essential pkg-config libwayland-dev libxkbcommon-dev libssl-dev curl xz-utils desktop-file-utils squashfs-tools makepkg pacman-package-manager
bash linux/package.sh
cargo test --locked --release
PATH="$PWD/target/linux-tools/bin:$PATH" python3 linux/fixtures.py
```

Для интеграционных тестов также требуется yt-dlp в PATH. Пакеты и контрольные суммы находятся в target/linux-dist. Для проверки обеих сборок в этом каталоге выполните `sha256sum -c SHA256SUMS-linux.txt`.

Включены [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/tag/2026.12.12) и [Node.js](https://nodejs.org/dist/v22.24.0/). Их лицензии приложены к сборке.

Для сопровождающего пакета AUR после выпуска Linux запустите `bash linux/publish-aur.sh` в клоне на Arch Linux. Проверка сверит описание и контрольную сумму с GitHub. Для публикации нужен аккаунт AUR с зарегистрированным ключом SSH и настроенный Git. Команда `bash linux/publish-aur.sh --publish` отправляет только PKGBUILD и .SRCINFO.
