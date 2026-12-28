// doomgeneric для kOS: SDL2 + Wayland, полноэкранный режим, app_id=doom.
// Оригинальный бэкенд doomgeneric (ozkl/doomgeneric), доработанный под kOS:
//   - окно создаётся сразу во весь экран (Sway: fullscreen);
//   - если аппаратный рендер недоступен (QEMU), берётся программный;
//   - картинка 640x400 масштабируется с сохранением пропорций;
//   - мышь: движение поворачивает, ЛКМ — огонь, ПКМ — «использовать».

#include "doomkeys.h"
#include "m_argv.h"
#include "doomgeneric.h"

#include <ctype.h>
#include <stdio.h>
#include <unistd.h>

#include <stdbool.h>
#include <SDL.h>

SDL_Window* window = NULL;
SDL_Renderer* renderer = NULL;
SDL_Texture* texture;

#define KEYQUEUE_SIZE 16

static unsigned short s_KeyQueue[KEYQUEUE_SIZE];
static unsigned int s_KeyQueueWriteIndex = 0;
static unsigned int s_KeyQueueReadIndex = 0;

// Поворот мышью: клавиша удерживается ровно один кадр, иначе Doom не успевает
// её обработать (нажатие и отпускание в одном тике дают нулевой поворот).
static int s_MouseTurn = 0;
static int s_MouseDX = 0;

static unsigned char convertToDoomKey(unsigned int key){
  switch (key)
    {
    case SDLK_RETURN:
      key = KEY_ENTER;
      break;
    case SDLK_ESCAPE:
      key = KEY_ESCAPE;
      break;
    case SDLK_LEFT:
      key = KEY_LEFTARROW;
      break;
    case SDLK_RIGHT:
      key = KEY_RIGHTARROW;
      break;
    case SDLK_UP:
      key = KEY_UPARROW;
      break;
    case SDLK_DOWN:
      key = KEY_DOWNARROW;
      break;
    case SDLK_LCTRL:
    case SDLK_RCTRL:
      key = KEY_FIRE;
      break;
    case SDLK_SPACE:
      key = KEY_USE;
      break;
    case SDLK_LSHIFT:
    case SDLK_RSHIFT:
      key = KEY_RSHIFT;
      break;
    case SDLK_LALT:
    case SDLK_RALT:
      key = KEY_LALT;
      break;
    case SDLK_F2:
      key = KEY_F2;
      break;
    case SDLK_F3:
      key = KEY_F3;
      break;
    case SDLK_F4:
      key = KEY_F4;
      break;
    case SDLK_F5:
      key = KEY_F5;
      break;
    case SDLK_F6:
      key = KEY_F6;
      break;
    case SDLK_F7:
      key = KEY_F7;
      break;
    case SDLK_F8:
      key = KEY_F8;
      break;
    case SDLK_F9:
      key = KEY_F9;
      break;
    case SDLK_F10:
      key = KEY_F10;
      break;
    case SDLK_F11:
      key = KEY_F11;
      break;
    case SDLK_EQUALS:
    case SDLK_PLUS:
      key = KEY_EQUALS;
      break;
    case SDLK_MINUS:
      key = KEY_MINUS;
      break;
    default:
      key = tolower(key);
      break;
    }

  return key;
}

static void addKeyToQueue(int pressed, unsigned int keyCode){
  unsigned char key = convertToDoomKey(keyCode);

  unsigned short keyData = (pressed << 8) | key;

  s_KeyQueue[s_KeyQueueWriteIndex] = keyData;
  s_KeyQueueWriteIndex++;
  s_KeyQueueWriteIndex %= KEYQUEUE_SIZE;
}
static void handleKeyInput(){
  SDL_Event e;

  // Отпускаем клавишу поворота, нажатую в прошлом кадре.
  if (s_MouseTurn != 0) {
    addKeyToQueue(0, s_MouseTurn > 0 ? SDLK_RIGHT : SDLK_LEFT);
    s_MouseTurn = 0;
  }

  while (SDL_PollEvent(&e)){
    if (e.type == SDL_QUIT){
      puts("Quit requested");
      atexit(SDL_Quit);
      exit(0);
    }
    if (e.type == SDL_KEYDOWN) {
      addKeyToQueue(1, e.key.keysym.sym);
    } else if (e.type == SDL_KEYUP) {
      addKeyToQueue(0, e.key.keysym.sym);
    } else if (e.type == SDL_MOUSEMOTION) {
      s_MouseDX += e.motion.xrel;
    } else if (e.type == SDL_MOUSEBUTTONDOWN || e.type == SDL_MOUSEBUTTONUP) {
      int pressed = (e.type == SDL_MOUSEBUTTONDOWN);
      if (e.button.button == SDL_BUTTON_LEFT) {
        addKeyToQueue(pressed, SDLK_LCTRL);   // огонь
      } else if (e.button.button == SDL_BUTTON_RIGHT) {
        addKeyToQueue(pressed, SDLK_SPACE);   // открыть дверь / нажать
      }
    }
  }

  // Мышь сдвинулась достаточно — поворачиваем на один кадр.
  if (s_MouseDX > 6) {
    addKeyToQueue(1, SDLK_RIGHT);
    s_MouseTurn = 1;
    s_MouseDX = 0;
  } else if (s_MouseDX < -6) {
    addKeyToQueue(1, SDLK_LEFT);
    s_MouseTurn = -1;
    s_MouseDX = 0;
  } else if (s_MouseDX > 2 || s_MouseDX < -2) {
    // Мелкое движение копим, чтобы не дёргать игрока.
  } else {
    s_MouseDX = 0;
  }
}


void DG_Init(){
  // Sway определяет окно по app_id; задаём имя приложения явно.
  SDL_SetHint(SDL_HINT_APP_NAME, "doom");
  // Пиксели Doom должны оставаться чёткими при растяжении на весь экран.
  SDL_SetHint(SDL_HINT_RENDER_SCALE_QUALITY, "0");

  if (SDL_Init(SDL_INIT_VIDEO) < 0) {
    fprintf(stderr, "doom: SDL_Init: %s\n", SDL_GetError());
    exit(1);
  }

  window = SDL_CreateWindow("DOOM",
                            SDL_WINDOWPOS_CENTERED,
                            SDL_WINDOWPOS_CENTERED,
                            DOOMGENERIC_RESX,
                            DOOMGENERIC_RESY,
                            SDL_WINDOW_SHOWN | SDL_WINDOW_FULLSCREEN_DESKTOP
                            );
  if (window == NULL) {
    fprintf(stderr, "doom: SDL_CreateWindow: %s\n", SDL_GetError());
    exit(1);
  }

  // В QEMU аппаратного ускорения может не быть — тогда программный рендер.
  renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_ACCELERATED);
  if (renderer == NULL) {
    renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE);
  }
  if (renderer == NULL) {
    fprintf(stderr, "doom: SDL_CreateRenderer: %s\n", SDL_GetError());
    exit(1);
  }

  // Логическое разрешение 640x400: масштаб с сохранением пропорций.
  SDL_RenderSetLogicalSize(renderer, DOOMGENERIC_RESX, DOOMGENERIC_RESY);
  SDL_SetRenderDrawColor(renderer, 0, 0, 0, 255);
  SDL_RenderClear(renderer);
  SDL_RenderPresent(renderer);

  texture = SDL_CreateTexture(renderer, SDL_PIXELFORMAT_RGB888, SDL_TEXTUREACCESS_TARGET, DOOMGENERIC_RESX, DOOMGENERIC_RESY);

  // Захватываем мышь для обзора; если Wayland не дал — играем с клавиатуры.
  SDL_SetRelativeMouseMode(SDL_TRUE);
}

void DG_DrawFrame()
{
  SDL_UpdateTexture(texture, NULL, DG_ScreenBuffer, DOOMGENERIC_RESX*sizeof(uint32_t));

  SDL_RenderClear(renderer);
  SDL_RenderCopy(renderer, texture, NULL, NULL);
  SDL_RenderPresent(renderer);

  handleKeyInput();
}

void DG_SleepMs(uint32_t ms)
{
  SDL_Delay(ms);
}

uint32_t DG_GetTicksMs()
{
  return SDL_GetTicks();
}

int DG_GetKey(int* pressed, unsigned char* doomKey)
{
  if (s_KeyQueueReadIndex == s_KeyQueueWriteIndex){
    //key queue is empty
    return 0;
  }else{
    unsigned short keyData = s_KeyQueue[s_KeyQueueReadIndex];
    s_KeyQueueReadIndex++;
    s_KeyQueueReadIndex %= KEYQUEUE_SIZE;

    *pressed = keyData >> 8;
    *doomKey = keyData & 0xFF;

    return 1;
  }

  return 0;
}

void DG_SetWindowTitle(const char * title)
{
  if (window != NULL){
    SDL_SetWindowTitle(window, title);
  }
}

int main(int argc, char **argv)
{
    doomgeneric_Create(argc, argv);

    for (int i = 0; ; i++)
    {
        doomgeneric_Tick();
    }


    return 0;
}
