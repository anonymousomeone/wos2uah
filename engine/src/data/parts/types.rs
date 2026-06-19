use super::ItemId;
use super::item_registry;
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Tag {
    Any,
    Fluid,
    Power,
    Solid,
    Ethernet,
    Trigger,
}
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum Filter {
    Tag(Tag),
    Item(ItemId)
}


impl Filter {
    pub fn is_subset_of(&self, other: &Filter) -> bool {
        match (self, other) {
            (Filter::Tag(Tag::Any), Filter::Tag(Tag::Any)) => true,
            (Filter::Tag(tag_a), Filter::Tag(Tag::Any)) => match tag_a {
                Tag::Solid | Tag::Power | Tag::Fluid | Tag::Ethernet | Tag::Trigger => true,
                _ => false,
            },
            (_, Filter::Tag(Tag::Any)) => true,
            (Filter::Tag(tag_a), Filter::Tag(tag_b)) => tag_a == tag_b,
            (Filter::Item(id), Filter::Tag(tag)) => {
                item_registry()
                    .get(*id)
                    .map(|item| Filter::Tag(item.tag).is_subset_of(&Filter::Tag(*tag)))
                    .unwrap_or(false)
            }
            (Filter::Tag(tag), Filter::Item(id)) => {
                item_registry()
                    .get(*id)
                    .map(|item| Filter::Tag(*tag).is_subset_of(&Filter::Tag(item.tag)))
                    .unwrap_or(false)
            }
            (Filter::Item(id_a), Filter::Item(id_b)) => id_a == id_b,
        }
    }
    pub fn part_of(&self) -> Vec<Filter> {
        match self {
            Filter::Tag(Tag::Any) => vec![Filter::Tag(Tag::Any)],
            Filter::Tag(tag) => vec![Filter::Tag(*tag), Filter::Tag(Tag::Any)],
            Filter::Item(id) => {
                if let Some(item) = item_registry().get(*id) {
                    vec![
                        Filter::Item(*id),
                        Filter::Tag(item.tag),
                        Filter::Tag(Tag::Any),
                    ]
                } else {
                    vec![Filter::Item(*id)]
                }
            }
        }
    }
}

mod tests {
    #[allow(unused_imports)]
    use super::*;
    #[test]
    fn test_filter_subset() {
        let item1 = item_registry().register("item1", Tag::Solid);
        let item2 = item_registry().register("item2", Tag::Fluid);
        let item3 = item_registry().register("item3", Tag::Solid);

        assert!(Filter::Tag(Tag::Any).is_subset_of(&Filter::Tag(Tag::Any)));
        assert!(Filter::Tag(Tag::Solid).is_subset_of(&Filter::Tag(Tag::Any)));
        assert!(!Filter::Tag(Tag::Power).is_subset_of(&Filter::Tag(Tag::Fluid)));
        assert!(Filter::Tag(Tag::Solid).is_subset_of(&Filter::Tag(Tag::Solid)));
        assert!(!Filter::Tag(Tag::Solid).is_subset_of(&Filter::Tag(Tag::Fluid)));


        assert!(Filter::Item(item1).is_subset_of(&Filter::Tag(Tag::Any)));
        assert!(Filter::Item(item1).is_subset_of(&Filter::Tag(Tag::Solid)));
        assert!(!Filter::Item(item1).is_subset_of(&Filter::Tag(Tag::Fluid)));

        assert!(Filter::Tag(Tag::Solid).is_subset_of(&Filter::Item(item1)));
        assert!(!Filter::Tag(Tag::Fluid).is_subset_of(&Filter::Item(item1)));

        assert!(Filter::Item(item1).is_subset_of(&Filter::Item(item1)));
        assert!(!Filter::Item(item1).is_subset_of(&Filter::Item(item2)));
        assert!(!Filter::Item(item1).is_subset_of(&Filter::Item(item3)));
    }
}