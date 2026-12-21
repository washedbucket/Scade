# Scade

[English](#scade) · [Türkçe](#türkçe) · [Español](#español) · [Русский](#русский) · [中文](#中文) · [日本語](#日本語)

Local code intelligence for AI agents, as a command line tool and a Model Context Protocol server. It builds a graph of files, symbols, calls and imports on the machine and answers queries from it without sending source anywhere.

`scade-gui` (in `app/`) is the desktop app. It shows the agents connected to the Cascade MCP servers on this computer and the tools they called, read from `~/.cascade/mcp-activity`; set `CASCADE_MCP_ACTIVITY` to another folder, or to nothing to turn recording off.

Every source file starts with a comment that says what it does.

## Programs and downloads

- `scade`: the command line tool and MCP server.
- `scade-gui`: the desktop app.

Built for Windows, macOS, Linux, FreeBSD, NetBSD and OpenBSD. Releases: <https://github.com/washedbucket/Scade/releases>. Website: <https://cascade-rs.com>.

License: BSD 3-Clause, see [LICENSE.md](LICENSE.md).

---

## Türkçe

### Scade

AI ajanları için yerel kod zekâsı; komut satırı aracı ve Model Context Protocol sunucusu olarak çalışır. Makinede dosyaların, sembollerin, çağrıların ve içe aktarmaların bir grafiğini oluşturur ve sorguları bu grafikten yanıtlar; kaynak kodu hiçbir yere göndermez.

`scade-gui` (`app/` içinde) masaüstü uygulamasıdır. Bu bilgisayardaki Cascade MCP sunucularına bağlı ajanları ve çağırdıkları araçları gösterir; bunlar `~/.cascade/mcp-activity` dosyasından okunur. Başka bir klasör kullanmak için `CASCADE_MCP_ACTIVITY` ayarlayın; kaydı kapatmak için boş bırakın.

Her kaynak dosya, ne yaptığını anlatan bir yorumla başlar.

### Programlar ve indirmeler

- `scade`: komut satırı aracı ve MCP sunucusu.
- `scade-gui`: masaüstü uygulaması.

Windows, macOS, Linux, FreeBSD, NetBSD ve OpenBSD için derlenir. Sürümler: <https://github.com/washedbucket/Scade/releases>. Web sitesi: <https://cascade-rs.com>.

Lisans: BSD 3-Clause, bkz. [LICENSE.md](LICENSE.md).

---

## Español

### Scade

Inteligencia de código local para agentes de IA, en forma de herramienta de línea de comandos y servidor del Model Context Protocol. Construye en la máquina un grafo de archivos, símbolos, llamadas e importaciones, y responde a las consultas a partir de él sin enviar el código fuente a ningún sitio.

`scade-gui` (en `app/`) es la aplicación de escritorio. Muestra los agentes conectados a los servidores MCP de Cascade en este equipo y las herramientas que han llamado, leídas de `~/.cascade/mcp-activity`; define `CASCADE_MCP_ACTIVITY` para usar otra carpeta, o déjalo vacío para desactivar el registro.

Cada archivo fuente empieza con un comentario que explica lo que hace.

### Programas y descargas

- `scade`: la herramienta de línea de comandos y el servidor MCP.
- `scade-gui`: la aplicación de escritorio.

Compilado para Windows, macOS, Linux, FreeBSD, NetBSD y OpenBSD. Versiones: <https://github.com/washedbucket/Scade/releases>. Sitio web: <https://cascade-rs.com>.

Licencia: BSD 3-Clause, véase [LICENSE.md](LICENSE.md).

---

## Русский

### Scade

Локальный анализ кода для ИИ-агентов в виде инструмента командной строки и сервера Model Context Protocol. Он строит на машине граф файлов, символов, вызовов и импортов и отвечает на запросы по нему, не отправляя исходный код никуда.

`scade-gui` (в `app/`) — настольное приложение. Оно показывает агентов, подключённых к серверам MCP Cascade на этом компьютере, и инструменты, которые они вызывали; данные читаются из `~/.cascade/mcp-activity`. Задайте `CASCADE_MCP_ACTIVITY`, чтобы использовать другую папку, или оставьте пустым, чтобы выключить запись.

Каждый исходный файл начинается с комментария, который объясняет, что он делает.

### Программы и загрузки

- `scade`: инструмент командной строки и сервер MCP.
- `scade-gui`: настольное приложение.

Собирается для Windows, macOS, Linux, FreeBSD, NetBSD и OpenBSD. Релизы: <https://github.com/washedbucket/Scade/releases>. Сайт: <https://cascade-rs.com>.

Лицензия: BSD 3-Clause, см. [LICENSE.md](LICENSE.md).

---

## 中文

### Scade

面向 AI 智能体的本地代码智能工具，以命令行工具和 Model Context Protocol 服务器的形式提供。它在本机构建文件、符号、调用和导入关系的图，并基于该图回答查询，不会将源代码发送到任何地方。

`scade-gui`（位于 `app/` 中）是桌面应用。它显示本机连接到 Cascade MCP 服务器的智能体以及它们调用过的工具，数据读取自 `~/.cascade/mcp-activity`。可以设置 `CASCADE_MCP_ACTIVITY` 指向其他文件夹，或将其设为空以关闭记录。

每个源文件开头都有一段注释，说明该文件的用途。

### 程序与下载

- `scade`：命令行工具和 MCP 服务器。
- `scade-gui`：桌面应用。

支持 Windows、macOS、Linux、FreeBSD、NetBSD 和 OpenBSD。发布版本：<https://github.com/washedbucket/Scade/releases>。网站：<https://cascade-rs.com>。

许可证：BSD 3-Clause，见 [LICENSE.md](LICENSE.md)。

---

## 日本語

### Scade

AI エージェント向けのローカルなコード理解ツールです。コマンドラインツールと Model Context Protocol サーバーとして提供されます。ファイル、シンボル、呼び出し、インポートのグラフをマシン上で構築し、そのグラフからクエリに答えます。ソースコードはどこにも送信されません。

`scade-gui`（`app/` 内）はデスクトップアプリです。このコンピューター上の Cascade MCP サーバーに接続されているエージェントと、それらが呼び出したツールを表示します。表示内容は `~/.cascade/mcp-activity` から読み込まれます。別のフォルダーを使うには `CASCADE_MCP_ACTIVITY` を設定し、記録を止めるには空にしてください。

すべてのソースファイルは、そのファイルの役割を説明するコメントで始まります。

### プログラムとダウンロード

- `scade`：コマンドラインツールと MCP サーバー。
- `scade-gui`：デスクトップアプリ。

Windows、macOS、Linux、FreeBSD、NetBSD、OpenBSD 向けにビルドできます。リリース：<https://github.com/washedbucket/Scade/releases>。ウェブサイト：<https://cascade-rs.com>。

ライセンス：BSD 3-Clause。詳細は [LICENSE.md](LICENSE.md) を参照してください。
