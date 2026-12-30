//! How arrays that serde does not know are written and read.

/// Arrays of any length.
pub(crate) mod long {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub(crate) fn serialize<Item: Serialize, Output: Serializer, const LENGTH: usize>(
        items: &[Item; LENGTH],
        output: Output,
    ) -> Result<Output::Ok, Output::Error> {
        items.as_slice().serialize(output)
    }

    pub(crate) fn deserialize<
        'input,
        Item: Deserialize<'input>,
        Input: Deserializer<'input>,
        const LENGTH: usize,
    >(
        input: Input,
    ) -> Result<[Item; LENGTH], Input::Error> {
        let items = Vec::deserialize(input)?;
        let count = items.len();
        items
            .try_into()
            .map_err(|_| Input::Error::invalid_length(count, &"as many items as the array has"))
    }
}

/// Shared records of bytes.
pub(crate) mod records {
    use std::sync::Arc;

    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub(crate) fn serialize<Output: Serializer, const SIZE: usize, const COUNT: usize>(
        records: &Arc<[[u8; SIZE]; COUNT]>,
        output: Output,
    ) -> Result<Output::Ok, Output::Error> {
        records.as_flattened().serialize(output)
    }

    pub(crate) fn deserialize<
        'input,
        Input: Deserializer<'input>,
        const SIZE: usize,
        const COUNT: usize,
    >(
        input: Input,
    ) -> Result<Arc<[[u8; SIZE]; COUNT]>, Input::Error> {
        let bytes = Vec::<u8>::deserialize(input)?;
        let (records, rest) = bytes.as_chunks();
        let records = records.try_into().ok().filter(|_| rest.is_empty());

        records
            .map(Arc::new)
            .ok_or_else(|| Input::Error::invalid_length(bytes.len(), &"the bytes of all records"))
    }
}
