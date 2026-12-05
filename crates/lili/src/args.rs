//! The argv contract: Lili3D parses the family's flags exactly like every sibling, through
//! `lili_interop::parse_args`. Flags it does not know are an error (exit 2), never ignored.

use lili_interop::argv::{parse_args, ArgError, Args};

/// Parse the process arguments (without the program name).
pub fn parse<I, S>(args: I) -> Result<Args, ArgError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    parse_args(args)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_flags_parse() {
        let a = parse(["--open", "house.sc", "--lang", "ar", "--theme", "dark", "--new-window"]).unwrap();
        assert_eq!(a.open.as_deref().unwrap().to_str().unwrap(), "house.sc");
        assert_eq!(a.lang.as_deref(), Some("ar"));
        assert!(a.new_window);
    }

    #[test]
    fn an_unknown_flag_is_an_error() {
        assert!(parse(["--frobnicate"]).is_err());
    }

    #[test]
    fn a_flag_without_its_value_is_an_error() {
        assert!(parse(["--open"]).is_err());
    }
}
