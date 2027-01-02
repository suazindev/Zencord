# ZenCord

Cliente de Discord para Windows 10 y 11, escrito en Rust. Ligero, en rojo, con banner y colores de perfil propios. Sin Electron y sin navegador dentro.

![Logo de ZenCord, un bocadillo con ojos en rojo](imagenes/zencord.jpg)

> ZenCord no es oficial ni está respaldado por Discord. Los clientes no oficiales van contra sus normas y
> **Discord puede suspender tu cuenta por usarlos**. No lo uses con una cuenta que no puedas perder.

## Descargar

**[Descargar ZenCord 1.1.0](https://github.com/suazindev/zencord/raw/main/descargas/ZenCord-Instalador.exe)** (94 MB)

1. Abre `ZenCord-Instalador.exe`.
2. El programa no está firmado, así que Windows puede avisar de que no reconoce al editor. Para seguir, pulsa **Más información > Ejecutar de todas formas**.
3. Pulsa **Instalar**. No pide permisos de administrador.

No se actualiza solo: para poner una versión nueva, abre su instalador. Conserva tu sesión y tus ajustes.

Para comprobar la descarga, compara su huella con la de [SHA256.txt](descargas/SHA256.txt):

```powershell
Get-FileHash .\ZenCord-Instalador.exe
```

## Qué hace

- Chats, servidores, llamadas de voz, cámara y pantalla compartida, con la interfaz que ya conoces.
- **Banner y colores de perfil:** en **Ajustes > Plugins > ProfileStudio** eliges dos colores y el enlace de un banner (Imgur, Catbox o GitHub) y pulsas **Publicar en mi perfil**. Solo los ve quien usa ZenCord.
- **Directos en 4K a tamaño completo**, sin reducirlos a 1440p.
- **Compartir en 1440p o 4K:** con el plugin FakeNitro puedes elegir esas calidades. Discord decide el bitrate y puede no aceptarlas sin Nitro. Saltarse esos límites también va contra sus normas.
- Plugins incluidos, temas de Vencord y BetterDiscord (sus colores, no su diseño) y CSS propio.
- Importa tus plugins de Vencord, guarda varios perfiles y pon tu propio tono de llamada.
- Cinco iconos para la aplicación e interfaz en español y otros idiomas.

| | |
|---|---|
| ![Página Acerca de](imagenes/acerca-de.png) | ![Página de temas](imagenes/temas.png) |

## Compilar

Hacen falta Rust 1.98 o posterior, las herramientas de C++ de Visual Studio, CMake, Ninja, NASM y LLVM.

```powershell
cargo run --release
```

`build-installer.cmd` crea el instalador en `dist`. `python packaging/brand/make-icons.py` vuelve a dibujar el logo y los iconos.

## Créditos y licencia

ZenCord es una versión modificada de [RustCord](https://github.com/VRonGitHub/RustCord), de VRonGitHub, que hizo la mayor parte del programa. No está hecho ni respaldado por su autor. Lo propio de ZenCord es el nombre, el logo, el aspecto en rojo, ProfileStudio y los directos en 4K a tamaño completo.

Es gratis y **solo para uso no comercial**, con la misma licencia que RustCord: [PolyForm Noncommercial 1.0.0](LICENSE).

> Required Notice: Copyright (c) 2026 VRonGitHub (https://github.com/VRonGitHub/RustCord)

Los componentes de terceros y sus licencias están en [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
