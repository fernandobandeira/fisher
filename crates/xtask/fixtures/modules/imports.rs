mod search {
    use super::*;
    use super /* parent */
        ::
        *;
    use super::{*};
    use {crate::Position, super::{Position as ParentPosition, {*}}};
    pub(crate) use super::super::*;
    #[cfg(test)]
    mod tests { use super::*; }
    use super::*;
    #[cfg(any(test, feature = "debug"))]
    mod optional {
        use super::*;
    }
    mod tests_by_name_only { use super::*; }
    fn precise() -> impl Sized + use<> {
        use super::*;
    }
    use super::*;
    use super::{table::{Item}, *};
    fn negate_block() -> bool {
        return !{ use super::*; false };
    }
    fn negate_expression() -> bool {
        (!{ use super::*; false })
    }
    pub(super) use super::self::*;
    pub(super) use super::{self::*, Window};
}
