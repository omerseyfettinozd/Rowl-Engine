/// Declares a JSON object: the struct, its reader and its writer come from one field list, so a
/// field cannot be read and then forgotten when writing.
///
/// `Name = Kind` makes it a whole file. Every object keeps the fields it does not know in `extra`.
/// Each field is `name "key": Type = mode`, where the mode is
/// - `required`: an error when missing,
/// - `or(value)`: `value` when missing, always written,
/// - `omit(value)`: `value` when missing, written only when different,
/// - `map`: a map that is empty when missing and refuses repeated keys,
/// - `omit_map`: the same, written only when not empty.
macro_rules! object {
    (
        $(#[$meta:meta])*
        $name:ident $(= $kind:ident)? {
            $( $(#[$field_meta:meta])* $field:ident $key:literal: $ty:ty = $mode:ident $(($default:expr))? ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub struct $name {
            $( $(#[$field_meta])* pub $field: $ty, )*
            /// Fields this version does not know; a known field of the same name wins on writing.
            pub extra: BTreeMap<String, Value>,
        }

        impl $name {
            const FORMAT: Option<Kind> = object!(@kind $($kind)?);
        }

        impl Serialize for $name {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                let mut map = serializer.serialize_map(None)?;
                if let Some(kind) = Self::FORMAT {
                    map.serialize_entry(FORMAT_KEY, &kind.format_text())?;
                }
                $( object!(@write $mode map, self.$field, $key $(, $default)?); )*
                let known: &[&str] = &[$($key),*];
                for (key, value) in &self.extra {
                    let is_format = Self::FORMAT.is_some() && key == FORMAT_KEY;
                    if !is_format && !known.contains(&key.as_str()) {
                        map.serialize_entry(key, value)?;
                    }
                }
                map.end()
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct ObjectVisitor;

                impl<'de> Visitor<'de> for ObjectVisitor {
                    type Value = $name;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("an object")
                    }

                    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<$name, A::Error> {
                        $( let mut $field: Option<$ty> = None; )*
                        let mut extra = BTreeMap::new();
                        while let Some(key) = map.next_key::<String>()? {
                            match key.as_str() {
                                $( $key => {
                                    if $field.is_some() {
                                        return Err(A::Error::duplicate_field($key));
                                    }
                                    $field = Some(object!(@read $mode map));
                                } )*
                                // Checked by `Document::from_json` before the fields are read.
                                FORMAT_KEY if $name::FORMAT.is_some() => {
                                    map.next_value::<IgnoredAny>()?;
                                }
                                _ => read_unique(&mut extra, key, &mut map)?,
                            }
                        }
                        Ok($name {
                            $( $field: object!(@finish $mode $field, $key $(, $default)?), )*
                            extra,
                        })
                    }
                }

                deserializer.deserialize_map(ObjectVisitor)
            }
        }

        $(
            impl Document for $name {
                const KIND: Kind = Kind::$kind;

                fn from_json(bytes: &[u8]) -> Result<Self, DocError> {
                    read_document(Self::KIND, bytes)
                }

                fn to_json(&self) -> Vec<u8> {
                    write_document(self)
                }
            }
        )?
    };

    (@kind) => { None };
    (@kind $kind:ident) => { Some(Kind::$kind) };

    (@read map $map:ident) => { $map.next_value::<UniqueKeys<_, _>>()?.0 };
    (@read omit_map $map:ident) => { $map.next_value::<UniqueKeys<_, _>>()?.0 };
    (@read $mode:ident $map:ident) => { $map.next_value()? };

    (@finish required $value:ident, $key:literal) => {
        $value.ok_or_else(|| A::Error::missing_field($key))?
    };
    (@finish map $value:ident, $key:literal) => { $value.unwrap_or_default() };
    (@finish omit_map $value:ident, $key:literal) => { $value.unwrap_or_default() };
    (@finish $mode:ident $value:ident, $key:literal, $default:expr) => {
        $value.unwrap_or_else(|| $default)
    };

    (@write omit $map:ident, $value:expr, $key:literal, $default:expr) => {
        if $value != $default {
            $map.serialize_entry($key, &$value)?;
        }
    };
    (@write omit_map $map:ident, $value:expr, $key:literal) => {
        if !$value.is_empty() {
            $map.serialize_entry($key, &$value)?;
        }
    };
    (@write $mode:ident $map:ident, $value:expr, $key:literal $(, $default:expr)?) => {
        $map.serialize_entry($key, &$value)?;
    };
}

pub(crate) use object;
