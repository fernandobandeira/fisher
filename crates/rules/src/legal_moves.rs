use crate::{Castle, CastlingRights, Color, Move, Piece, PieceKind, Position, Promotion, Square};

mod king_safety;

use king_safety::KingSafety;

const KNIGHT_OFFSETS: [(i8, i8); 8] = [
    (-2, -1),
    (-2, 1),
    (-1, -2),
    (-1, 2),
    (1, -2),
    (1, 2),
    (2, -1),
    (2, 1),
];
const DIAGONALS: [(i8, i8); 4] = [(-1, -1), (-1, 1), (1, -1), (1, 1)];
const ORTHOGONALS: [(i8, i8); 4] = [(-1, 0), (0, -1), (0, 1), (1, 0)];
const CASTLES: [Castle; 2] = [Castle::Kingside, Castle::Queenside];

impl Square {
    fn offset_to(self, to: Self) -> (i8, i8) {
        (
            to.file.0.cast_signed() - self.file.0.cast_signed(),
            to.rank.0.cast_signed() - self.rank.0.cast_signed(),
        )
    }

    fn direction_to(self, to: Self) -> Option<(i8, i8)> {
        let (file, rank) = self.offset_to(to);
        (self != to && (file == 0 || rank == 0 || file.abs() == rank.abs()))
            .then_some((file.signum(), rank.signum()))
    }
}

impl Position {
    /// Lists all moves that leave the mover's king out of check.
    #[must_use]
    pub fn legal_moves(&self) -> Vec<Move> {
        let mut legal = Vec::with_capacity(32);
        let king = self.king_square();

        let safety = KingSafety::new(self, king);
        let mut pseudo_legal = Vec::with_capacity(8);
        for from in Square::all() {
            let Some(piece) = self.mover_at(from) else {
                continue;
            };
            self.pseudo_legal_moves(from, piece, &mut pseudo_legal);
            legal.extend(
                pseudo_legal
                    .drain(..)
                    .filter(|&movement| {
                        self.leaves_king_safe(from, piece.kind, movement, king, &safety)
                    })
                    .map(|movement| Move {
                        from,
                        to: movement.to,
                        promotion: movement.promotion(),
                    }),
            );
        }
        legal
    }

    /// Lists all legal captures and promotions to a queen in legal move order.
    /// Includes en passant and capturing promotions to any piece.
    #[must_use]
    pub fn legal_captures_and_queen_promotions(&self) -> Vec<Move> {
        let mut selected = Vec::new();
        let king = self.king_square();
        let safety = KingSafety::new(self, king);
        let mut pseudo_legal = Vec::with_capacity(8);
        for from in Square::all() {
            let Some(piece) = self.mover_at(from) else {
                continue;
            };
            self.pseudo_legal_moves(from, piece, &mut pseudo_legal);
            for movement in pseudo_legal.drain(..) {
                let eligible = matches!(
                    movement.kind,
                    MoveKind::EnPassant(_) | MoveKind::Promotion(Promotion::Queen)
                ) || self.piece_at(movement.to).is_some();
                if eligible && self.leaves_king_safe(from, piece.kind, movement, king, &safety) {
                    selected.push(Move {
                        from,
                        to: movement.to,
                        promotion: movement.promotion(),
                    });
                }
            }
        }
        selected
    }

    /// Returns whether the side to move has no legal move.
    #[must_use]
    pub fn is_terminal(&self) -> bool {
        let king = self.king_square();
        let safety = KingSafety::new(self, king);
        let mut pseudo_legal = Vec::new();
        for from in Square::all() {
            let Some(piece) = self.mover_at(from) else {
                continue;
            };
            self.pseudo_legal_moves(from, piece, &mut pseudo_legal);
            if pseudo_legal
                .drain(..)
                .any(|movement| self.leaves_king_safe(from, piece.kind, movement, king, &safety))
            {
                return false;
            }
        }
        true
    }

    /// Finds a legal move that matches the two squares and optional promotion.
    #[must_use]
    pub fn legal_move(
        &self,
        from: Square,
        to: Square,
        promotion: Option<Promotion>,
    ) -> Option<Move> {
        let movement = Move {
            from,
            to,
            promotion,
        };
        self.legal_move_details(movement)?;
        Some(movement)
    }

    /// Returns the position after playing the move, or `None` if it is illegal here.
    #[must_use]
    pub fn play(&self, movement: Move) -> Option<Self> {
        let (piece, pseudo_legal) = self.legal_move_details(movement)?;
        let mut next = self.play_pseudo_legal(movement.from, piece, pseudo_legal);
        next.hash_legal_en_passant();
        Some(next)
    }

    /// Switches the side to move and clears en passant for a hypothetical search.
    /// The board, castling rights and clocks are preserved. Returns `None` in check.
    #[must_use]
    pub fn after_null_move(&self) -> Option<Self> {
        if self.is_in_check() {
            return None;
        }
        let mut next = *self;
        if let Some(target) = next.en_passant_square() {
            next.position_hash ^= crate::en_passant_key(target);
        }
        next.en_passant = None;
        next.hashed_en_passant = false;
        next.side_to_move = next.side_to_move.opposite();
        next.position_hash ^= crate::WHITE_TO_MOVE;
        Some(next)
    }

    fn legal_move_details(&self, movement: Move) -> Option<(Piece, PseudoLegalMove)> {
        let Move {
            from,
            to,
            promotion,
        } = movement;
        let piece = self.mover_at(from)?;
        let kind = self.move_kind(from, to, piece, promotion)?;
        let king = self.king_square();
        let safe = match kind {
            MoveKind::Castling(castle) => {
                !self.is_in_check() && self.castling_squares_are_safe(from, to, castle)
            }
            MoveKind::Ordinary if piece.kind == PieceKind::King => {
                self.king_destination_is_safe(from, to)
            }
            MoveKind::EnPassant(captured) => self.en_passant_is_safe(king, from, to, captured),
            MoveKind::Ordinary | MoveKind::Promotion(_) | MoveKind::DoublePawnAdvance(_) => {
                self.non_king_move_is_safe(king, from, to, piece, to)
            }
        };
        safe.then_some((piece, PseudoLegalMove { to, kind }))
    }

    fn move_kind(
        &self,
        from: Square,
        to: Square,
        piece: Piece,
        promotion: Option<Promotion>,
    ) -> Option<MoveKind> {
        let target = self.piece_at(to);
        if target.is_some_and(|target| !target.can_be_captured_by(piece.color)) {
            return None;
        }
        if piece.kind == PieceKind::Pawn {
            return self.pawn_move_kind(from, to, piece.color, target, promotion);
        }
        if promotion.is_some() {
            return None;
        }
        match piece.kind {
            PieceKind::Knight if KNIGHT_OFFSETS.contains(&from.offset_to(to)) => {
                Some(MoveKind::Ordinary)
            }
            PieceKind::King if from.is_adjacent_to(to) => Some(MoveKind::Ordinary),
            // Castling rights are set only with the king at home and are lost on its first move.
            PieceKind::King => CASTLES
                .into_iter()
                .find(|&castle| {
                    to == castle.king_destination(piece.color)
                        && self.can_castle_from_home(piece.color, castle)
                })
                .map(MoveKind::Castling),
            PieceKind::Bishop | PieceKind::Rook | PieceKind::Queen => {
                let direction = from.direction_to(to)?;
                (king_safety::slides_along(piece.kind, direction)
                    && self.slider_path_is_clear(from, to, direction))
                .then_some(MoveKind::Ordinary)
            }
            PieceKind::Pawn | PieceKind::Knight => None,
        }
    }

    fn pawn_move_kind(
        &self,
        from: Square,
        to: Square,
        color: Color,
        target: Option<Piece>,
        promotion: Option<Promotion>,
    ) -> Option<MoveKind> {
        let (file, rank) = from.offset_to(to);
        let advance = color.pawn_advance();
        if file == 0 && rank == advance + advance && from.rank.0 == color.pawn_home_rank() {
            let passed = from.offset(0, advance)?;
            return (target.is_none() && self.piece_at(passed).is_none() && promotion.is_none())
                .then_some(MoveKind::DoublePawnAdvance(passed));
        }
        if rank != advance || file.abs() > 1 {
            return None;
        }
        if file != 0 && target.is_none() {
            return self
                .en_passant_capture(from, to, color)
                .filter(|_| promotion.is_none())
                .map(MoveKind::EnPassant);
        }
        if (file == 0) != target.is_none() || color.is_promotion_rank(to) != promotion.is_some() {
            return None;
        }
        Some(promotion.map_or(MoveKind::Ordinary, MoveKind::Promotion))
    }

    fn slider_path_is_clear(&self, from: Square, to: Square, (file, rank): (i8, i8)) -> bool {
        let mut square = from;
        while let Some(next) = square.offset(file, rank) {
            if next == to {
                return true;
            }
            if self.piece_at(next).is_some() {
                return false;
            }
            square = next;
        }
        false
    }

    fn mover_at(&self, square: Square) -> Option<Piece> {
        self.piece_at(square)
            .filter(|piece| piece.color == self.side_to_move)
    }

    #[must_use]
    pub fn is_in_check(&self) -> bool {
        self.is_attacked(self.king_square(), self.side_to_move.opposite())
    }

    fn king_square(&self) -> Square {
        match self.side_to_move {
            Color::White => self.white_king,
            Color::Black => self.black_king,
        }
    }

    fn pseudo_legal_moves(&self, from: Square, piece: Piece, moves: &mut Vec<PseudoLegalMove>) {
        match piece.kind {
            PieceKind::Pawn => self.pawn_moves(from, piece.color, moves),
            PieceKind::Knight => self.leaper_moves(from, piece.color, &KNIGHT_OFFSETS, moves),
            PieceKind::Bishop => self.slider_moves(from, piece.color, &DIAGONALS, moves),
            PieceKind::Rook => self.slider_moves(from, piece.color, &ORTHOGONALS, moves),
            PieceKind::Queen => {
                self.slider_moves(from, piece.color, &DIAGONALS, moves);
                self.slider_moves(from, piece.color, &ORTHOGONALS, moves);
            }
            PieceKind::King => {
                self.leaper_moves(from, piece.color, &DIAGONALS, moves);
                self.leaper_moves(from, piece.color, &ORTHOGONALS, moves);
                self.castling_moves(from, piece, moves);
            }
        }
    }

    fn pawn_moves(&self, from: Square, color: Color, moves: &mut Vec<PseudoLegalMove>) {
        let advance = color.pawn_advance();
        if let Some(to) = from
            .offset(0, advance)
            .filter(|&to| self.piece_at(to).is_none())
        {
            PseudoLegalMove::push_pawn_move(moves, to, color);
            if from.rank.0 == color.pawn_home_rank()
                && let Some(double) = to
                    .offset(0, advance)
                    .filter(|&to| self.piece_at(to).is_none())
            {
                moves.push(PseudoLegalMove {
                    to: double,
                    kind: MoveKind::DoublePawnAdvance(to),
                });
            }
        }
        self.pawn_captures(from, color, moves);
    }

    fn pawn_captures(&self, from: Square, color: Color, moves: &mut Vec<PseudoLegalMove>) {
        let advance = color.pawn_advance();
        for file in [-1, 1] {
            if let Some(to) = from.offset(file, advance) {
                match self.piece_at(to) {
                    Some(target) if target.can_be_captured_by(color) => {
                        PseudoLegalMove::push_pawn_move(moves, to, color);
                    }
                    None => {
                        if let Some(captured) = self.en_passant_capture(from, to, color) {
                            moves.push(PseudoLegalMove {
                                to,
                                kind: MoveKind::EnPassant(captured),
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn en_passant_capture(&self, from: Square, to: Square, color: Color) -> Option<Square> {
        let captured = Square::new(to.file.0, from.rank.0);
        (self.en_passant == Some(to)
            && self.has_piece_at(captured, color.opposite(), PieceKind::Pawn))
        .then_some(captured)
    }

    fn leaper_moves(
        &self,
        from: Square,
        color: Color,
        offsets: &[(i8, i8)],
        moves: &mut Vec<PseudoLegalMove>,
    ) {
        for &(file, rank) in offsets {
            if let Some(to) = from.offset(file, rank)
                && self
                    .piece_at(to)
                    .is_none_or(|piece| piece.can_be_captured_by(color))
            {
                moves.push(PseudoLegalMove::ordinary(to));
            }
        }
    }

    fn slider_moves(
        &self,
        from: Square,
        color: Color,
        directions: &[(i8, i8)],
        moves: &mut Vec<PseudoLegalMove>,
    ) {
        for &(file, rank) in directions {
            let mut square = from;
            while let Some(to) = square.offset(file, rank) {
                square = to;
                if let Some(piece) = self.piece_at(to) {
                    if piece.can_be_captured_by(color) {
                        moves.push(PseudoLegalMove::ordinary(to));
                    }
                    break;
                }
                moves.push(PseudoLegalMove::ordinary(to));
            }
        }
    }

    fn castling_moves(&self, from: Square, king: Piece, moves: &mut Vec<PseudoLegalMove>) {
        let color = king.color;
        if from != color.king_home() {
            return;
        }
        for castle in CASTLES {
            if self.can_castle_from_home(color, castle) {
                moves.push(PseudoLegalMove {
                    to: castle.king_destination(color),
                    kind: MoveKind::Castling(castle),
                });
            }
        }
    }

    fn can_castle_from_home(&self, color: Color, castle: Castle) -> bool {
        self.castling_rights.has(color, castle)
            && self.has_piece_at(castle.rook_home(color), color, PieceKind::Rook)
            && castle.between_files().iter().all(|&file| {
                self.piece_at(Square::new(file, color.home_rank()))
                    .is_none()
            })
    }

    fn leaves_king_safe(
        &self,
        from: Square,
        kind: PieceKind,
        movement: PseudoLegalMove,
        king: Square,
        safety: &KingSafety,
    ) -> bool {
        match movement.kind {
            MoveKind::Castling(castle) => {
                !safety.in_check() && self.castling_squares_are_safe(from, movement.to, castle)
            }
            MoveKind::EnPassant(captured) => {
                self.en_passant_is_safe(king, from, movement.to, captured)
            }
            MoveKind::Ordinary if kind == PieceKind::King => {
                self.king_destination_is_safe(from, movement.to)
            }
            MoveKind::Ordinary | MoveKind::Promotion(_) | MoveKind::DoublePawnAdvance(_) => {
                safety.allows(from, movement.to)
            }
        }
    }

    fn king_destination_is_safe(&self, from: Square, to: Square) -> bool {
        // Attack tests start beyond the target square. Its occupant cannot attack it.
        !king_safety::is_attacked(to, self.side_to_move.opposite(), |square| {
            if square == from {
                None
            } else {
                self.piece_at(square)
            }
        })
    }

    fn castling_squares_are_safe(&self, from: Square, to: Square, castle: Castle) -> bool {
        let color = self.side_to_move;
        let transit = castle.king_transit_square(color);
        // The rook starts at the edge. If it could shield the destination after
        // moving, the same attack would reach the transit square as the king crosses.
        self.king_destination_is_safe(from, transit) && self.king_destination_is_safe(from, to)
    }

    fn en_passant_is_safe(&self, king: Square, from: Square, to: Square, captured: Square) -> bool {
        self.non_king_move_is_safe(
            king,
            from,
            to,
            Piece {
                color: self.side_to_move,
                kind: PieceKind::Pawn,
            },
            captured,
        )
    }

    fn non_king_move_is_safe(
        &self,
        king: Square,
        from: Square,
        to: Square,
        piece: Piece,
        captured: Square,
    ) -> bool {
        // The destination blocks a ray. Vacating the source or removing the
        // en passant pawn can open another one.
        !king_safety::is_attacked(king, piece.color.opposite(), |square| {
            if square == to {
                Some(piece)
            } else if square == from || square == captured {
                None
            } else {
                self.piece_at(square)
            }
        })
    }

    fn play_pseudo_legal(&self, from: Square, piece: Piece, movement: PseudoLegalMove) -> Self {
        #[cfg(test)]
        crate::tests::POSITIONS_BUILT.update(|count| count + 1);

        let mut next = *self;
        if next.hashed_en_passant
            && let Some(target) = next.en_passant
        {
            next.position_hash ^= crate::en_passant_key(target);
        }
        next.hashed_en_passant = false;
        let captured = next.move_pieces(from, piece, movement);
        next.castling_rights
            .after_move(from, movement.to, piece, captured);
        if next.castling_rights != self.castling_rights {
            next.position_hash ^= crate::castling_key(CastlingRights(
                next.castling_rights.0 ^ self.castling_rights.0,
            ));
        }
        next.advance_clocks(piece, captured);
        next.side_to_move = piece.color.opposite();
        next.position_hash ^= crate::WHITE_TO_MOVE;
        next
    }

    pub(super) fn hash_legal_en_passant(&mut self) {
        if let Some(target) = self.en_passant
            && self.can_capture_en_passant(target)
        {
            self.position_hash ^= crate::en_passant_key(target);
            self.hashed_en_passant = true;
        }
    }

    fn can_capture_en_passant(&self, target: Square) -> bool {
        let color = self.side_to_move;
        let behind = -color.pawn_advance();
        let Some(captured) = target.offset(0, behind) else {
            return false;
        };
        let king = self.king_square();
        [-1, 1].into_iter().any(|file| {
            target.offset(file, behind).is_some_and(|from| {
                self.has_piece_at(from, color, PieceKind::Pawn)
                    && self.en_passant_is_safe(king, from, target, captured)
            })
        })
    }

    fn move_pieces(
        &mut self,
        from: Square,
        piece: Piece,
        movement: PseudoLegalMove,
    ) -> Option<Piece> {
        let to = movement.to;
        let mut captured = self.piece_at(to);
        if piece.kind == PieceKind::King {
            match piece.color {
                Color::White => self.white_king = to,
                Color::Black => self.black_king = to,
            }
        }
        self.set_piece(from, None);
        self.en_passant = None;

        match movement.kind {
            MoveKind::DoublePawnAdvance(passed_square) => self.en_passant = Some(passed_square),
            MoveKind::EnPassant(captured_square) => {
                captured = self.piece_at(captured_square);
                self.set_piece(captured_square, None);
            }
            MoveKind::Castling(castle) => {
                self.set_piece(castle.rook_home(piece.color), None);
                self.put(
                    castle.rook_destination(piece.color),
                    Piece {
                        color: piece.color,
                        kind: PieceKind::Rook,
                    },
                );
            }
            MoveKind::Ordinary | MoveKind::Promotion(_) => {}
        }

        self.put(
            to,
            Piece {
                kind: movement
                    .promotion()
                    .map_or(piece.kind, Promotion::piece_kind),
                ..piece
            },
        );
        captured
    }

    fn advance_clocks(&mut self, piece: Piece, captured: Option<Piece>) {
        self.halfmove_clock = if captured.is_some() || piece.kind == PieceKind::Pawn {
            0
        } else {
            self.halfmove_clock.saturating_add(1)
        };
        if piece.color == Color::Black {
            self.fullmove_number = self.fullmove_number.saturating_add(1);
        }
    }

    pub(super) fn is_attacked(&self, target: Square, attacker: Color) -> bool {
        king_safety::is_attacked(target, attacker, |square| self.piece_at(square))
    }
}

#[derive(Clone, Copy)]
struct PseudoLegalMove {
    to: Square,
    kind: MoveKind,
}

#[derive(Clone, Copy)]
enum MoveKind {
    Ordinary,
    Promotion(Promotion),
    DoublePawnAdvance(Square),
    EnPassant(Square),
    Castling(Castle),
}

impl PseudoLegalMove {
    const fn ordinary(to: Square) -> Self {
        Self {
            to,
            kind: MoveKind::Ordinary,
        }
    }

    const fn promotion(self) -> Option<Promotion> {
        if let MoveKind::Promotion(promotion) = self.kind {
            Some(promotion)
        } else {
            None
        }
    }

    fn push_pawn_move(moves: &mut Vec<Self>, to: Square, color: Color) {
        if color.is_promotion_rank(to) {
            for promotion in [
                Promotion::Queen,
                Promotion::Rook,
                Promotion::Bishop,
                Promotion::Knight,
            ] {
                moves.push(Self {
                    to,
                    kind: MoveKind::Promotion(promotion),
                });
            }
        } else {
            moves.push(Self::ordinary(to));
        }
    }
}

impl Promotion {
    const fn piece_kind(self) -> PieceKind {
        match self {
            Self::Knight => PieceKind::Knight,
            Self::Bishop => PieceKind::Bishop,
            Self::Rook => PieceKind::Rook,
            Self::Queen => PieceKind::Queen,
        }
    }
}

impl Piece {
    fn can_be_captured_by(self, color: Color) -> bool {
        // A king is never a target: Position::from_fen rejects a FEN in which the color that is not
        // the side to move is in check, and no legal move leaves the mover's own king in check.
        self.color != color
    }
}

impl Color {
    fn is_promotion_rank(self, to: Square) -> bool {
        to.rank.0 == self.opposite().home_rank()
    }

    const fn opposite(self) -> Self {
        match self {
            Self::White => Self::Black,
            Self::Black => Self::White,
        }
    }

    const fn pawn_home_rank(self) -> u8 {
        match self {
            Self::White => 1,
            Self::Black => 6,
        }
    }

    const fn pawn_advance(self) -> i8 {
        match self {
            Self::White => 1,
            Self::Black => -1,
        }
    }
}

impl Castle {
    const fn between_files(self) -> &'static [u8] {
        match self {
            Self::Kingside => &[5, 6],
            Self::Queenside => &[1, 2, 3],
        }
    }

    const fn king_destination(self, color: Color) -> Square {
        let file = match self {
            Self::Kingside => 6,
            Self::Queenside => 2,
        };
        Square::new(file, color.home_rank())
    }

    const fn rook_destination(self, color: Color) -> Square {
        self.king_transit_square(color)
    }

    const fn king_transit_square(self, color: Color) -> Square {
        let file = match self {
            Self::Kingside => 5,
            Self::Queenside => 3,
        };
        Square::new(file, color.home_rank())
    }
}

impl CastlingRights {
    fn after_move(&mut self, from: Square, to: Square, piece: Piece, captured: Option<Piece>) {
        match piece.kind {
            PieceKind::King => {
                for castle in CASTLES {
                    self.remove(piece.color, castle);
                }
            }
            PieceKind::Rook => self.remove_rook(piece.color, from),
            PieceKind::Pawn | PieceKind::Knight | PieceKind::Bishop | PieceKind::Queen => {}
        }

        if let Some(Piece {
            kind: PieceKind::Rook,
            color,
        }) = captured
        {
            self.remove_rook(color, to);
        }
    }

    fn remove(&mut self, color: Color, castle: Castle) {
        self.0 &= !Self::mask(color, castle);
    }

    fn remove_rook(&mut self, color: Color, square: Square) {
        for castle in CASTLES {
            if square == castle.rook_home(color) {
                self.remove(color, castle);
            }
        }
    }
}
