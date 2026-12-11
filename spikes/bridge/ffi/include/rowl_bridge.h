#ifndef ROWL_BRIDGE_H
#define ROWL_BRIDGE_H

/* cbindgen ile üretildi; elle düzenleme. */

#include <stdarg.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

enum RowlStatus
#if __STDC_VERSION__ >= 202311L
  : int32_t
#endif // __STDC_VERSION__ >= 202311L
 {
  RowlStatus_Ok = 0,
  RowlStatus_NotFound = 1,
  RowlStatus_InvalidJson = 2,
  RowlStatus_ObjectNotFound = 3,
  RowlStatus_FieldNotFound = 4,
  RowlStatus_InvalidHandle = 5,
  RowlStatus_InvalidUtf8 = 6,
  RowlStatus_BufferTooSmall = 7,
  RowlStatus_Panic = 8,
  RowlStatus_InvalidArgument = 9,
};
#if __STDC_VERSION__ >= 202311L
typedef enum RowlStatus RowlStatus;
#else
typedef int32_t RowlStatus;
#endif // __STDC_VERSION__ >= 202311L

/**
 * Ölçüm tabanı: hiçbir iş yapmayan çağrı (sınırın çıplak maliyeti).
 */
uint64_t rowl_noop(uint64_t x);

/**
 * # Safety
 * `path` `path_len` bayt okunabilir; `out_handle` yazılabilir olmalı.
 */
RowlStatus rowl_scene_open(const uint8_t *path, uintptr_t path_len, uintptr_t *out_handle);

RowlStatus rowl_scene_close(uintptr_t handle);

/**
 * # Safety
 * Dizgi işaretçileri verilen uzunlukta okunabilir olmalı.
 */
RowlStatus rowl_component_set_field(uintptr_t handle,
                                    uint64_t object_id,
                                    const uint8_t *component,
                                    uintptr_t component_len,
                                    const uint8_t *field,
                                    uintptr_t field_len,
                                    const uint8_t *json,
                                    uintptr_t json_len);

/**
 * # Safety
 * Dizgi işaretçileri okunabilir; `buf` `cap` bayt yazılabilir; `out_len` yazılabilir olmalı.
 */
RowlStatus rowl_component_get_field(uintptr_t handle,
                                    uint64_t object_id,
                                    const uint8_t *component,
                                    uintptr_t component_len,
                                    const uint8_t *field,
                                    uintptr_t field_len,
                                    uint8_t *buf,
                                    uintptr_t cap,
                                    uintptr_t *out_len);

/**
 * Bu iş parçacığındaki son hatanın iletisi (UTF-8), çağıranın tamponuna.
 *
 * # Safety
 * `buf` `cap` bayt yazılabilir; `out_len` yazılabilir olmalı.
 */
RowlStatus rowl_last_error(uint8_t *buf, uintptr_t cap, uintptr_t *out_len);

/**
 * "Alan değişti" aboneliği. Geri çağırmadaki dizgiler yalnız çağrı süresince geçerlidir.
 * Dönüş: abonelik kimliği (0 = hata).
 */
uint64_t rowl_subscribe(uintptr_t handle,
                        void (*callback)(void *user_data,
                                         uint64_t object_id,
                                         const uint8_t *component,
                                         uintptr_t component_len,
                                         const uint8_t *field,
                                         uintptr_t field_len,
                                         const uint8_t *json,
                                         uintptr_t json_len),
                        void *user_data);

RowlStatus rowl_unsubscribe(uintptr_t handle, uint64_t subscription);

/**
 * Yalnız testler için: kayıt defteri kilidini tutarken deneme paniği atar (üretimde olmaz).
 */
RowlStatus rowl_debug_panic(uintptr_t handle);

/**
 * Yalnız testler için: panik bayrağını sıfırlar ve kayıt defterini temizler (üretimde olmaz).
 */
void rowl_debug_reset(void);

#endif  /* ROWL_BRIDGE_H */
