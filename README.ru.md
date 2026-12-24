[English](README.md) | Русский

# vfxd

Типы фиксированного размера, которые сериализуются в rkyv-архив и проверяют полезную нагрузку перед доступом.

## Обзор

**vfxd** предоставляет шесть типов значений со встроенным хранением: числовые примитивы, буферы сырых байтов и строки фиксированной ёмкости. Каждый тип представляет собой обычную запись-значение с приватными полями, геттерами только для чтения и единым контрактом работы с архивом:

- конструирование из значения, байтового массива, байтового среза или строки;
- **to_aligned_vec** для сериализации через rkyv;
- **access** для валидированного zero-copy заимствования архивного значения;
- **from_bytes** для валидированной десериализации в собственное значение.

Строки усекаются до последней корректной границы символа UTF-8, помещающейся в ёмкость (либо преобразуются посимвольно в **FixedString**), и никогда не подменяются запасными значениями. Все операции, способные завершиться ошибкой, сообщают о ней через единый тип **VfxdError**.

История выпусков ведётся в [CHANGELOG.md](CHANGELOG.md).

## Типы

| Тип | Модуль | Полезная нагрузка | Ёмкость | Поле длины | Примечания |
|---|---|---|---|---|---|
| **Prim\<T\>** | **vfxd::prim** | Один числовой примитив **T: Number** | **size_of::\<T\>()** | Отсутствует | **u8**, **u16**, **u32**, **u64**, **u128**, **i8**, **i16**, **i32**, **i64**, **i128**, **f32**, **f64**; **Number** запечатан |
| **Binary\<N\>** | **vfxd::binary** | Сырые байты **[u8; N]** | **N** | Отсутствует | **Binary::new**, **TryFrom<&[u8]>** (дополняет короткий ввод нулями, возвращает **TooLong** для длинного), **iter_f32** |
| **Fictum** | **vfxd::fictum** | Строка UTF-8 | 507 байт (**FICTUM_DATA_MAX_SIZE**) | **u16** | Дополнительное поле **id: u8**; создаётся через **Fictum::new(&str, u8)** |
| **Verum** | **vfxd::verum** | Строка UTF-8 | 2046 байт (**VERUM_DATA_MAX_SIZE**) | **u16** | Размер структуры — 2048 байт (2 KiB, **VERUM_MEM_SIZE**) |
| **FixedString\<N\>** | **vfxd::string** | Строка ASCII | **N**, ограничение **N <= u8::MAX** проверяется во время компиляции | **u8** | Каждый символ вне ASCII заменяется на **'?'** |
| **BigString\<N\>** | **vfxd::big_string** | Строка UTF-8 | **N**, ограничение **N <= u32::MAX** проверяется во время компиляции | **u32** | Создаётся через **From<&str>** |

Все шесть типов реализуют производные **Debug, Clone, Copy, PartialEq, Eq, Archive, Serialize, Deserialize** и хранят поля приватными. Нативные и архивные геттеры предоставляют **value** (**Prim**), **bytes** (**Binary** и строковые типы), **len** и **id** (строковые типы, где применимо). Строковые типы дополнительно предоставляют **as_str** и **as_str_from_archived -> Result<&str, VfxdError>**; **Binary::iter_f32** выдаёт значения **f32** в порядке little-endian из последовательных групп по четыре байта и игнорирует замыкающие **N % 4** байт.

## Флаги функций

Каждый модуль типа включается собственным пустым флагом функции:

| Флаг | Модуль | Содержимое |
|---|---|---|
| **prim** | **vfxd::prim** | **Prim\<T\>** и запечатанный трейт **Number** |
| **binary** | **vfxd::binary** | **Binary\<N\>** |
| **fictum** | **vfxd::fictum** | **Fictum** |
| **verum** | **vfxd::verum** | **Verum** |
| **string** | **vfxd::string** | **FixedString\<N\>** |
| **big_string** | **vfxd::big_string** | **BigString\<N\>** |
| **full** | Все шесть модулей | Включает **prim**, **binary**, **fictum**, **verum**, **string** и **big_string** |

**default = []**: без включённых функций доступен только модуль **vfxd::error**, компилируемый всегда. Используйте функцию **full** или **--all-features** в командах сборки и тестирования.

## Использование

### Сводный пример

```rust
use vfxd::big_string::BigString;
use vfxd::binary::Binary;
use vfxd::error::VfxdError;
use vfxd::fictum::Fictum;
use vfxd::prim::Prim;
use vfxd::string::FixedString;
use vfxd::verum::Verum;

fn main() -> Result<(), VfxdError> {
    // Prim: сериализация, заимствование архивного значения, десериализация.
    let prim = Prim::new(42_i32);
    let archive = prim.to_aligned_vec()?;
    let archived_prim = Prim::<i32>::access(&archive)?;
    assert_eq!(archived_prim.value(), 42);
    assert_eq!(Prim::<i32>::from_bytes(&archive)?, prim);

    // Binary: сырые байты, итерация f32 в little-endian, дополнение в TryFrom.
    let binary = Binary::new([0, 0, 128, 63]); // 1.0_f32 в little-endian
    assert_eq!(binary.iter_f32().collect::<Vec<_>>(), vec![1.0_f32]);
    let short = Binary::<4>::try_from(&[1, 2][..])?;
    assert_eq!(short.bytes(), &[1, 2, 0, 0]);
    let archive = binary.to_aligned_vec()?;
    let archived_binary = Binary::<4>::access(&archive)?;
    assert_eq!(archived_binary.bytes(), &[0, 0, 128, 63]);

    // Fictum: строка UTF-8 с байтовым идентификатором.
    let fictum = Fictum::new("hello", 7);
    assert_eq!(fictum.as_str()?, "hello");
    assert_eq!(fictum.id(), 7);
    let archive = fictum.to_aligned_vec()?;
    let archived_fictum = Fictum::access(&archive)?;
    assert_eq!(Fictum::as_str_from_archived(archived_fictum)?, "hello");
    assert_eq!(Fictum::from_bytes(&archive)?, fictum);

    // Verum: строка UTF-8 ёмкостью до 2046 байт.
    let verum = Verum::from("hello");
    let archive = verum.to_aligned_vec()?;
    let archived_verum = Verum::access(&archive)?;
    assert_eq!(archived_verum.len(), 5);
    assert_eq!(Verum::from_bytes(&archive)?, verum);

    // FixedString: строка ASCII с посимвольной заменой на '?'.
    let fixed = FixedString::<8>::from("café");
    assert_eq!(fixed.as_str()?, "caf?");
    let archive = fixed.to_aligned_vec()?;
    let archived_fixed = FixedString::<8>::access(&archive)?;
    assert_eq!(archived_fixed.len(), 4);
    assert_eq!(FixedString::<8>::from_bytes(&archive)?, fixed);

    // BigString: строка UTF-8 с произвольной ёмкостью до u32::MAX.
    let big = BigString::<16>::from("hello");
    let archive = big.to_aligned_vec()?;
    let archived_big = BigString::<16>::access(&archive)?;
    assert_eq!(archived_big.len(), 5);
    assert_eq!(BigString::<16>::from_bytes(&archive)?, big);

    Ok(())
}
```

### Пример обработки ошибок

```rust
use vfxd::binary::Binary;
use vfxd::error::VfxdError;
use vfxd::fictum::Fictum;

// Ввод длиннее целевой фиксированной ёмкости.
assert!(matches!(
    Binary::<4>::try_from(&[1, 2, 3, 4, 5][..]),
    Err(VfxdError::TooLong { max: 4, actual: 5 })
));

// Недостоверные или повреждённые байты архива.
assert!(matches!(
    Fictum::from_bytes(b"not an archive"),
    Err(VfxdError::Archive(_))
));
```

## Валидация и ошибки

**access** и **from_bytes** сначала выполняют валидацию архива rkyv (byte check), а затем семантическую проверку для строковых типов: сохранённая длина не должна превышать ёмкость типа (**N**, **FICTUM_DATA_MAX_SIZE** или **VERUM_DATA_MAX_SIZE**). Нарушения возвращаются как **VfxdError::InvalidLength**. Строковые аксессоры **as_str** и **as_str_from_archived** защитно ограничивают сохранённую длину и проверяют UTF-8; они тотальны и никогда не паникуют.

Все операции, способные завершиться ошибкой, возвращают **Result<_, VfxdError>**. Тип ошибки определён в **src/error.rs**, компилируется всегда и помечен **#[non_exhaustive]**:

| Вариант | Значение |
|---|---|
| **Archive(rkyv::rancor::Error)** | Ошибка валидации, сериализации или десериализации архива rkyv |
| **InvalidUtf8(core::str::Utf8Error)** | Полезная нагрузка фиксированной строки не является корректным UTF-8 |
| **TooLong { max, actual }** | Входной срез длиннее целевой фиксированной ёмкости |
| **InvalidLength { max, actual }** | Архивное или десериализованное значение хранит длину больше ёмкости |

**VfxdError** реализует **core::fmt::Display** и **std::error::Error**; **source()** делегирует вложенной ошибке для **Archive** и **InvalidUtf8**. Преобразования из **rkyv::rancor::Error** и **core::str::Utf8Error** реализованы через **From**, поэтому оператор **?** сохраняет исходную причину.

## Требования и проверка

- Rust edition 2024, минимальная поддерживаемая версия компилятора **1.98.1**, **std**.
- Единственная зависимость времени исполнения: **rkyv** (требование **0.8.17**, функция **bytecheck**). **rancor::Error** реэкспортируется rkyv как **rkyv::rancor**.

Поскольку **default = []**, проверки необходимо запускать со всеми включёнными функциями:

```text
cargo check --all-features
cargo fmt --check
cargo clippy --all-features --all-targets
cargo test --all-features
```

**cargo test --all-features** также запускает примеры Rustdoc во всех модулях.

## Лицензия

Проект распространяется по лицензии MIT. См. [LICENSE](LICENSE).

Copyright (c) 2026 tessera-v
