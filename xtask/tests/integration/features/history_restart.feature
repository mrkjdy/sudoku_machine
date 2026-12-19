Feature: Resume and retry puzzles from History
  Scenario: Resume two attempts with the same seed after restarting
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 1 displays "5"
    When I click row 1, column 2
    And I type "6"
    And the game timer reaches 5 seconds
    Then the playthrough is saved with "6" in row 1, column 2 and at least 5 seconds
    When I choose Pause
    Then the Home screen is shown
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    And row 1, column 2 is empty
    When I click row 1, column 2
    And I type "8"
    And the game timer reaches 2 seconds
    Then the playthrough is saved with "8" in row 1, column 2 and at least 2 seconds
    When I choose Pause
    Then the Home screen is shown
    When I close and reopen the game
    Then the two saved attempts for seed "test" have distinct entries and timers
    When I choose History
    Then the History screen is shown
    When I choose History attempt 1
    Then the attempt with 8 in row 1, column 2 is restored
    When I choose Pause
    Then the Home screen is shown
    When I choose History
    Then the History screen is shown
    When I choose History attempt 2
    Then the attempt with 6 in row 1, column 2 is restored

  Scenario: Retry a saved attempt and keep the earlier progress in History
    Given the New Puzzle screen is open
    When I enter the seed "test"
    And I choose Start
    Then the Game screen is shown
    When I click row 1, column 2
    And I type "6"
    And the game timer reaches 3 seconds
    Then the playthrough is saved with "6" in row 1, column 2 and at least 3 seconds
    When I choose Pause
    And I close and reopen the game
    And I choose History
    Then the History screen is shown
    When I retry History attempt 1
    Then the Game screen is shown
    And row 1, column 1 displays "5"
    And row 1, column 2 is empty
    And the game timer starts at zero
    And the playthrough is saved with "" in row 1, column 2 and at least 0 seconds
    And storage has two independent playthroughs with the same seed
    When I choose Pause
    And I choose History
    Then the History screen is shown
    When I choose History attempt 2
    Then row 1, column 2 displays "6"
    And the game timer already shows at least 3 seconds

  Scenario Outline: Resume a past attempt from the filtered History list with <pointer>
    Given the New Puzzle screen is open
    When I enter the seed "older-puzzle"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "current-puzzle"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose History
    Then the History screen is shown
    When I <gesture> the History search field
    And I type "missing"
    And I <gesture> the History clear button
    And I type "older"
    And I <resume>
    Then the Game screen is shown
    And the seed "older-puzzle" is displayed

    Examples:
      | pointer | gesture | resume                   |
      | a mouse | click   | choose History attempt 1 |

    @browser
    Examples:
      | pointer | gesture | resume                                                                   |
      | a touch | tap     | press the key sequence "Arrow Down, Arrow Down, Arrow Down, Arrow Down, Enter" |

  @browser
  Scenario: Touching Clear restores browser focus after leaving History search with the keyboard
    Given the game is opened on a phone viewport of 390 by 844
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "stone-garden"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose History
    Then the History screen is shown
    When I tap the History search field
    And I drag from the Copy Seed button for History attempt 1
    Then the browser and game keep focus on History Search
    When I tap beside History Search
    Then the browser and game lose focus on History Search
    When I tap the History search field
    And I type "missing"
    And I press Arrow Down
    And I tap the History clear button
    And I type "stone"
    And I choose History attempt 1
    Then the Game screen is shown
    And the seed "stone-garden" is displayed

  @browser
  Scenario Outline: Keep History Search visible while the software keyboard pans the <orientation> viewport
    Given the game is opened on a phone viewport of <width> by <height>
    When I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "stone-garden"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose History
    Then the History screen is shown
    When I tap the History search field
    And the simulated software keyboard leaves <visible> vertical pixels visible at offset 32
    Then the game canvas is <visible> pixels tall at offset 32
    And the browser History Search field remains focused above the keyboard
    When I type "stone"
    And I tap the History clear button
    Then the browser History Search field remains focused above the keyboard
    When I press Escape
    Then the History screen is shown
    And the game canvas is <visible> pixels tall at offset 32
    When the simulated software keyboard closes
    Then the canvas fills the normal viewport
    When I tap the History search field
    And the simulated software keyboard leaves 22 vertical pixels visible at offset 32
    Then the game canvas is 22 pixels tall at offset 32
    And the browser History Search field remains focused above the keyboard
    When I press Escape
    And I press Escape
    Then the Home screen is shown
    And the canvas fills the normal viewport

    Examples:
      | orientation | width | height | visible |
      | portrait    | 390   | 844    | 180     |
      | landscape   | 844   | 390    | 125     |

  @browser
  Scenario: Continue and retry a long-seed History card with the keyboard in a narrow window
    Given the New Puzzle screen is open
    When I enter the seed "1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    Then the Home screen is shown
    When I choose History
    Then the History screen is shown
    When I resize the browser viewport to 280 by 600
    Then the browser exposes the visible History action as "Continue Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Arrow Down
    And I press Arrow Down
    And I press Arrow Down
    Then the browser exposes the focused History action as "Copy seed for Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Arrow Down
    Then the browser exposes the focused History action as "Retry Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Arrow Down
    Then the browser exposes the focused History action as "Continue Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Enter
    Then the Game screen is shown
    When I choose Pause
    And I choose History
    Then the History screen is shown
    And the browser exposes the visible History action as "Retry Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Arrow Down
    And I press Arrow Down
    And I press Arrow Down
    And I press Arrow Down
    Then the browser exposes the focused History action as "Retry Classic, seed 1234567890abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz, History entry 1"
    When I press Enter
    Then the Game screen is shown
    And the game timer starts at zero

  @browser
  Scenario: Copy the selected History seed and announce the clipboard result
    Given the New Puzzle screen is open
    When I enter the seed "older-puzzle"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose New Puzzle
    Then the New Puzzle screen is shown
    When I enter the seed "current-puzzle"
    And I choose Start
    Then the Game screen is shown
    When I choose Pause
    And I choose History
    Then the History screen is shown
    When the browser requires a trusted release for clipboard writes
    And I copy the seed from History attempt 2
    And the clipboard write completes
    Then the browser receives the seed "older-puzzle" and announces "Copied"
    And the browser exposes the focused History action as "Copy seed for Classic, seed older-puzzle, History entry 2"
    When the browser requires a trusted release for clipboard writes
    And I drag from the Copy Seed button for History attempt 2
    Then the browser has received 0 clipboard writes
    When I tap the Copy Seed button for History attempt 2
    Then the browser has received 1 clipboard write
    When I tap the Copy Seed button for History attempt 2
    And the clipboard write completes
    Then the browser receives the seed "older-puzzle" and announces "Copied"
    When the browser rejects clipboard writes
    And I press Enter
    Then the browser receives the seed "older-puzzle" and announces "Could not copy"
    And the browser exposes the focused History action as "Copy seed for Classic, seed older-puzzle, History entry 2"
    When the browser requires a trusted key press for clipboard writes
    And I press the key sequence "Arrow Up, Arrow Up, Arrow Up, Enter"
    And the clipboard write completes
    Then the browser receives the seed "current-puzzle" and announces "Copied"
    And the browser exposes the focused History action as "Copy seed for Classic, seed current-puzzle, History entry 1"
    When the browser requires a trusted key press for clipboard writes
    And I press the key sequence "Space, Space"
    And the clipboard write completes
    Then the browser receives the seed "current-puzzle" and announces "Copied"
