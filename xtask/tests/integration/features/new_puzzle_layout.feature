Feature: Start a puzzle on a short screen

  @browser
  Scenario: Reach Start by touch in a short landscape viewport
    Given the New Puzzle screen is open
    When I resize the browser viewport to 844 by 210
    Then Start is clipped in the New Puzzle form
    When I swipe up in the New Puzzle form
    Then Start is fully visible in the New Puzzle form
    And Back is clipped in the New Puzzle form
    When I drag from Start in New Puzzle
    Then the New Puzzle screen is shown
    When I swipe up in the New Puzzle form
    Then Start is fully visible in the New Puzzle form
    And Start reaches the top of the New Puzzle form
    When I tap Start in New Puzzle
    Then the Game screen is shown

  @browser
  Scenario: Keyboard navigation reveals Start in a short viewport
    Given the New Puzzle screen is open
    When I resize the browser viewport to 844 by 210
    Then Start is clipped in the New Puzzle form
    When I press the key sequence "Arrow Down, Arrow Down, Arrow Down, Arrow Down"
    Then Start is fully visible in the New Puzzle form
    When I press the key sequence "Enter"
    Then the Game screen is shown

  @browser
  Scenario: Keep Seed editable as the software keyboard changes the visible height
    Given the game is open on Home
    When I resize the browser viewport to 844 by 390
    And I enable browser touch emulation
    And I choose New Puzzle
    Then the New Puzzle screen is shown
    When I tap Seed in New Puzzle
    Then the browser Seed field remains focused above the keyboard
    When the simulated software keyboard leaves 105 vertical pixels visible at offset 16
    Then the browser Seed field remains focused above the keyboard
    When the simulated software keyboard leaves 22 vertical pixels visible at offset 16
    Then the browser Seed field remains focused above the keyboard
    When I type "short-screen-seed"
    Then the seed field displays "short-screen-seed"
    When the simulated software keyboard closes
    Then Start is fully visible in the New Puzzle form
    When I tap Start in New Puzzle
    Then the Game screen is shown
    And the seed "short-screen-seed" is displayed
