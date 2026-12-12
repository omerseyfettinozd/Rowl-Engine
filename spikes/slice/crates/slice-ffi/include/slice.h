#ifndef ROWL_SLICE_H
#define ROWL_SLICE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Dikey dilim editör köprüsü (M3). Elle yazılmış C ABI; csbindgen kullanılmaz.
 *
 * Sözleşme (ADR 0003 deseni):
 *  - Durum döndüren işlevler başarıda 0, hatada -1 döner; ayrıntı aynı iş
 *    parçacığında slice_last_error ile okunur.
 *  - slice_frame_json / slice_last_error gerekli bayt sayısını döner:
 *    out_buf == NULL ve cap == 0 ile çağrı boyutu sorar; tampon küçükse hiçbir
 *    şey yazılmaz, gerekli boyut döner ve çağıran büyütüp yeniden dener.
 *    Başarıda yazılan bayt sayısına ek olarak cap > uzunluk ise son yazılabilir
 *    bayta bir NUL yazılır (uzunluğa dahil değildir).
 *  - Her giriş catch_unwind ile sarılıdır; Rust paniği bu sınırı geçmez.
 *    Panikten sonra köprü POISONED olur: slice_close ve slice_last_error
 *    dışında her çağrı -1 döner. Motor ancak süreç yeniden başlayınca açılır.
 *  - Tutamak sahipliği: slice_open'ın döndürdüğü işaretçi slice_close ile
 *    tam bir kez serbest bırakılır. NULL tutamakla çağrı -1 döner (close(NULL)
 *    dahil); serbest bırakılmış tutamakla çağrı tanımsızdır.
 *  - Dizgiler NUL ile sonlanan UTF-8'dir, yalnız çağrı süresince ödünç alınır.
 */

typedef struct SliceHandle SliceHandle;

/* Oyunu açar. game_dir içinde project.rowl.json ve sahneler bulunur;
 * save_dir yoksa oluşturulur. Hata durumunda NULL döner. */
SliceHandle *slice_open(const char *game_dir, const char *save_dir);

/* Tutamacı serbest bırakır. Panik sonrası bile güvenlidir. 0 / -1. */
int slice_close(SliceHandle *handle);

/* Sonraki satıra ilerler (Input::Advance). 0 / -1. */
int slice_advance(SliceHandle *handle);

/* Seçimi uygular (Input::Choose(option_id)). 0 / -1. */
int slice_choose(SliceHandle *handle, const char *option_id);

/* Frame'in JSON'unu tampona yazar; gerekli baytı döner (-1: hata). Alanlar:
 * background (string|null), sprites [{id,image,x,y_bottom,height,flip_x,tint}],
 * textbox {speaker,text,line_id,speaker_color}|null,
 * choices [{id,text,enabled,hint}], revision, ended, notice. */
int slice_frame_json(SliceHandle *handle, uint8_t *out_buf, size_t cap);

/* Sahne dosyasındaki content_id = line_id olan diyalog satırının metnini
 * değiştirir: dosya atomik yazılır (aynı dizinde geçici + rename), oyun
 * projeyi yeniden okuyup aynı konumdan (kayıt/yükleme ile) devam eder.
 * Not: konum, save_dir içindeki 1. kayıt yuvası geçici olarak kullanılıp
 * eski içeriği geri yüklenerek korunur; save_dir editörde geçici dizindir.
 * 0 / -1. */
int slice_set_line_text(SliceHandle *handle, const char *line_id, const char *text);

/* Son hatanın metnini yazar; gerekli baytı döner (-1: hata). */
int slice_last_error(uint8_t *out_buf, size_t cap);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* ROWL_SLICE_H */
