# FloatingAX v0.2.0

**FloatingAX** (por **AlexP**) es un lanzador flotante rápido y personalizable para Windows construido con **Tauri v2**, **Rust**, **React** y **TypeScript**. Combina una **Cápsula de aplicaciones** siempre a mano con un **Hub de Juegos** completo con carátulas automáticas e información enriquecida desde **LaunchBox GamesDB**.

---

## Características principales

- **Cápsula flotante (`Alt + Space` por defecto)**
  - Posicionable en los bordes **inferior, superior, izquierdo o derecho** de la pantalla.
  - Cantidad de íconos visibles configurable (**3 a 9 espacios**) con navegación circular por rueda del mouse.
  - Efecto de **burbuja dinámica estilo macOS** al pasar el cursor, soporte para múltiples cápsulas con **atajos globales independientes**, renombrado, reordenamiento y anclaje en barra de tareas.
- **Hub de Juegos (`Alt + G` por defecto)**
  - Detección automática de bibliotecas de **Steam**, **Epic Games**, **Riot Games**, **Microsoft Store / Xbox**, además de soporte para **Ports / PC** y **Emuladores / ROMs** (Switch, PS4, Wii, GameCube, etc.).
  - Integración con **LaunchBox GamesDB** para descargar automáticamente **portadas frontales**, **contraportadas** (con giro al pasar el cursor), **cajas físicas Box 3D transparentes (.png)**, **banners** e **información traducida al español** (editable manualmente desde el modal del juego).
  - Búsqueda manual y reemplazo individual de **Portada vista frontal** o **Portada Box 3D**, además de actualización masiva desde el Hub o Ajustes.
  - Insignias reales de consola y tienda (opcionales), pestañas reordenables con clic derecho, fijado y arrastre libre de la ventana.
- **Personalización independiente**
  - Ajustes separados para **Cápsula** y **Hub de Juegos**, temas claro/oscuro/sistema, colores de acento, opacidad/transparencia real (hasta **5%**), fondo con foto personalizada (desenfoque y oscurecido) y **efecto navideño de nieve**.

---

## Descarga e instalación

1. Ve a la pestaña **[Releases](../../releases)** de este repositorio.
2. Descarga **`FloatingAX_0.2.0_x64-setup.exe`**.
3. Ejecuta el instalador en Windows 10/11 (x64) y sigue el asistente.

---

## Desarrollo local

Requisitos: **Node.js**, **Rust (MSVC)** y **WebView2**.

```bash
npm install
npm run tauri dev
```

Para generar el instalador de Windows (`setup.exe`):

```bash
npm run tauri build
```
